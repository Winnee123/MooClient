//! Installs the bundled startup agent in one explicitly selected Lunar profile.
//! Profile edits are refused while Lunar or a game window is open.

use rusqlite::{params, Connection, OpenFlags, OptionalExtension, TransactionBehavior};
use std::{
    ops::Range,
    path::{Path, PathBuf},
    time::Duration,
};
use windows_sys::Win32::{
    Foundation::{CloseHandle, INVALID_HANDLE_VALUE},
    System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W,
        TH32CS_SNAPPROCESS,
    },
};

#[derive(Debug, Clone, Eq, PartialEq)]
pub struct EligibleProfile {
    pub id: String,
    pub name: String,
    pub game_version: String,
    pub agent_installed: bool,
}

#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub enum InstallOutcome {
    Installed,
    Updated,
    AlreadyInstalled,
}

pub struct ProfileSetup {
    database: PathBuf,
    agent_dir: PathBuf,
    enforce_idle: bool,
}

impl ProfileSetup {
    /// Finds Lunar's profile database without creating or changing it.
    pub fn open_default() -> Result<Self, String> {
        let home = std::env::var_os("USERPROFILE")
            .ok_or_else(|| "No se encontró USERPROFILE.".to_owned())?;
        let local = std::env::var_os("LOCALAPPDATA")
            .ok_or_else(|| "No se encontró LOCALAPPDATA.".to_owned())?;
        Ok(Self {
            database: PathBuf::from(home).join(".lunarclient/db/profiles.db"),
            agent_dir: PathBuf::from(local).join("MooClient/agent"),
            enforce_idle: true,
        })
    }

    /// Returns only standard Lunar 1.8.9 profiles without Forge or another loader.
    pub fn eligible_profiles(&self) -> Result<Vec<EligibleProfile>, String> {
        let connection = self.connect(OpenFlags::SQLITE_OPEN_READ_ONLY)?;
        let mut query = connection
            .prepare("SELECT id, name, type, major_game_version, game_version, loaders, jvm_arguments FROM profiles WHERE type = 'lunar' AND game_version = '1.8.9'")
            .map_err(db_error)?;
        let rows = query
            .query_map([], ProfileRow::from_row)
            .map_err(db_error)?;
        let mut profiles = Vec::new();
        for row in rows {
            let row = row.map_err(db_error)?;
            if !row.is_standard_lunar_189() {
                continue;
            }
            let managed =
                managed_range(row.jvm_arguments.as_deref().unwrap_or(""), &self.agent_dir)?;
            profiles.push(EligibleProfile {
                id: row.id,
                name: row.name.unwrap_or_default(),
                game_version: row.game_version,
                agent_installed: managed.is_some(),
            });
        }
        Ok(profiles)
    }

    /// A previous MooClient installation distinguishes an existing choice.
    /// Profile names and database order are never used to resolve a tie.
    pub fn selected_standard_profile(&self) -> Result<String, String> {
        let profiles = self.eligible_profiles()?;
        let selected = match profiles.as_slice() {
            [] => {
                return Err(
                    "Crea en Lunar un perfil estándar 1.8.9 sin Forge para MooClient.".to_owned(),
                )
            }
            [profile] => profile,
            _ => {
                let mut installed = profiles.iter().filter(|p| p.agent_installed);
                match (installed.next(), installed.next()) {
                    (Some(profile), None) => profile,
                    _ => return Err("Hay varios perfiles Lunar 1.8.9 y no se puede identificar uno solo para MooClient. No se modificó ninguno.".to_owned()),
                }
            }
        };
        if selected.id.trim().is_empty()
            || selected.id.len() > 128
            || selected.id.chars().any(char::is_control)
        {
            return Err("El identificador del perfil de Lunar no es válido.".to_owned());
        }
        Ok(selected.id.clone())
    }

    /// Appends or updates only MooClient's -javaagent argument on the selected profile.
    pub fn install(&self, profile_id: &str, jar_path: &Path) -> Result<InstallOutcome, String> {
        self.ensure_idle()?;
        let argument = self.agent_argument(jar_path)?;
        let mut connection = self.connect(OpenFlags::SQLITE_OPEN_READ_WRITE)?;
        let transaction = connection
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(db_error)?;
        let mut profile = read_profile(&transaction, profile_id)?;
        if !profile.is_standard_lunar_189() {
            return Err("El perfil seleccionado no es Lunar 1.8.9 estándar sin Forge.".to_owned());
        }
        let old = profile.jvm_arguments.take().unwrap_or_default();
        let (next, outcome) = match managed_range(&old, &self.agent_dir)? {
            None if old.is_empty() => (argument, InstallOutcome::Installed),
            None => (format!("{old} {argument}"), InstallOutcome::Installed),
            Some(range) if agent_path(&old[range.clone()]) == agent_path(&argument) => {
                (old, InstallOutcome::AlreadyInstalled)
            }
            Some(range) => {
                let mut updated = old;
                updated.replace_range(range, &argument);
                (updated, InstallOutcome::Updated)
            }
        };
        profile.jvm_arguments = Some(next);
        if outcome != InstallOutcome::AlreadyInstalled {
            let changed = transaction
                .execute(
                    "UPDATE profiles SET jvm_arguments = ?1 WHERE id = ?2",
                    params![profile.jvm_arguments, profile_id],
                )
                .map_err(db_error)?;
            if changed != 1 {
                return Err("Lunar no actualizó exactamente un perfil.".to_owned());
            }
        }
        // Verify after any SQLite triggers have run. Returning before commit
        // drops the rusqlite transaction and rolls back the entire update.
        if read_profile(&transaction, profile_id)? != profile {
            return Err(
                "La verificación del perfil de Lunar falló. Se revirtió el cambio.".to_owned(),
            );
        }
        self.ensure_idle()?;
        transaction.commit().map_err(db_error)?;
        Ok(outcome)
    }

    /// Removes only the MooClient agent argument. Other JVM arguments retain their text.
    pub fn uninstall(&self, profile_id: &str) -> Result<bool, String> {
        self.ensure_idle()?;
        let mut connection = self.connect(OpenFlags::SQLITE_OPEN_READ_WRITE)?;
        let transaction = connection
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(db_error)?;
        let profile = read_profile(&transaction, profile_id)?;
        let old = profile.jvm_arguments.unwrap_or_default();
        let removed = if let Some(range) = managed_range(&old, &self.agent_dir)? {
            let next = remove_argument(&old, range);
            transaction
                .execute(
                    "UPDATE profiles SET jvm_arguments = ?1 WHERE id = ?2",
                    params![if next.is_empty() { None } else { Some(next) }, profile_id],
                )
                .map_err(db_error)?;
            true
        } else {
            false
        };
        self.ensure_idle()?;
        transaction.commit().map_err(db_error)?;
        Ok(removed)
    }

    fn connect(&self, flags: OpenFlags) -> Result<Connection, String> {
        let connection = Connection::open_with_flags(&self.database, flags)
            .map_err(|error| format!("No se pudo abrir la base de perfiles de Lunar: {error}"))?;
        connection
            .busy_timeout(Duration::from_secs(2))
            .map_err(db_error)?;
        Ok(connection)
    }

    fn agent_argument(&self, jar_path: &Path) -> Result<String, String> {
        if !jar_path.is_absolute() || !jar_path.is_file() {
            return Err("El JAR integrado de MooClient no existe en una ruta absoluta.".to_owned());
        }
        let actual = jar_path.canonicalize().map_err(|error| error.to_string())?;
        let agent_dir = self
            .agent_dir
            .canonicalize()
            .map_err(|error| error.to_string())?;
        let filename = jar_path
            .file_name()
            .and_then(|value| value.to_str())
            .unwrap_or("");
        if actual.parent() != Some(agent_dir.as_path()) || !is_moo_jar_name(filename) {
            return Err("El JAR no está en la carpeta de agentes de MooClient.".to_owned());
        }
        let path = jar_path
            .to_str()
            .ok_or_else(|| "La ruta del JAR no es Unicode válido.".to_owned())?;
        Ok(format!("-javaagent:\"{path}\""))
    }

    fn ensure_idle(&self) -> Result<(), String> {
        if self.enforce_idle
            && (lunar_launcher_running()? || !crate::minecraft::pids_del_juego().is_empty())
        {
            return Err(
                "Cierra Lunar Client y el juego antes de configurar el perfil de MooClient."
                    .to_owned(),
            );
        }
        Ok(())
    }
}

fn db_error(error: rusqlite::Error) -> String {
    format!("Error en la base de perfiles de Lunar: {error}")
}

#[derive(PartialEq, Eq)]
struct ProfileRow {
    id: String,
    name: Option<String>,
    kind: String,
    major_version: String,
    game_version: String,
    loaders: String,
    jvm_arguments: Option<String>,
}

impl ProfileRow {
    fn from_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<Self> {
        Ok(Self {
            id: row.get(0)?,
            name: row.get(1)?,
            kind: row.get(2)?,
            major_version: row.get::<_, Option<String>>(3)?.unwrap_or_default(),
            game_version: row.get(4)?,
            loaders: row.get::<_, Option<String>>(5)?.unwrap_or_default(),
            jvm_arguments: row.get(6)?,
        })
    }

    fn is_standard_lunar_189(&self) -> bool {
        self.kind == "lunar"
            && self.major_version == "1.8"
            && self.game_version == "1.8.9"
            && serde_json::from_str::<Vec<String>>(&self.loaders)
                .is_ok_and(|loaders| loaders == ["ichor"])
    }
}

fn read_profile(connection: &Connection, id: &str) -> Result<ProfileRow, String> {
    connection
        .query_row(
            "SELECT id, name, type, major_game_version, game_version, loaders, jvm_arguments FROM profiles WHERE id = ?1",
            [id],
            ProfileRow::from_row,
        )
        .optional()
        .map_err(db_error)?
        .ok_or_else(|| "No se encontró el perfil seleccionado de Lunar.".to_owned())
}

fn is_moo_jar_name(name: &str) -> bool {
    name.strip_prefix("moo-agent-")
        .and_then(|rest| rest.strip_suffix(".jar"))
        .is_some_and(|hash| hash.len() == 64 && hash.bytes().all(|byte| byte.is_ascii_hexdigit()))
}

// Lunar may quote either the argument as a whole or only its path.
fn agent_path(raw: &str) -> Option<&str> {
    fn unquote(s: &str) -> &str {
        s.strip_prefix('"')
            .and_then(|s| s.strip_suffix('"'))
            .unwrap_or(s)
    }
    let path = unquote(unquote(raw).strip_prefix("-javaagent:")?);
    (!path.contains('"')).then_some(path)
}

fn managed_range(input: &str, agent_dir: &Path) -> Result<Option<Range<usize>>, String> {
    let dir = agent_dir
        .to_str()
        .ok_or_else(|| "La ruta del agente no es Unicode válido.".to_owned())?;
    let prefix = format!(
        "{}\\",
        dir.trim_end_matches(['\\', '/'])
            .replace('/', "\\")
            .to_lowercase()
    );
    let mut result = None;
    for range in argument_ranges(input)? {
        let Some(path) = agent_path(&input[range.clone()]) else {
            continue;
        };
        let normalized = path.replace('/', "\\").to_lowercase();
        if let Some(filename) = normalized.strip_prefix(&prefix) {
            if !filename.contains('\\') && is_moo_jar_name(filename) {
                if result.is_some() {
                    return Err("El perfil contiene varios agentes de MooClient. Revisa sus argumentos JVM.".to_owned());
                }
                result = Some(range);
            }
        }
    }
    Ok(result)
}

fn argument_ranges(input: &str) -> Result<Vec<Range<usize>>, String> {
    let mut result = Vec::new();
    let mut start = None;
    let mut quoted = false;
    let mut backslashes = 0usize;
    for (index, character) in input.char_indices() {
        if character.is_whitespace() && !quoted {
            if let Some(begin) = start.take() {
                result.push(begin..index);
            }
        } else {
            start.get_or_insert(index);
            if character == '"' && backslashes % 2 == 0 {
                quoted = !quoted;
            }
        }
        backslashes = if character == '\\' {
            backslashes + 1
        } else {
            0
        };
    }
    if quoted {
        return Err("Los argumentos JVM del perfil tienen comillas sin cerrar.".to_owned());
    }
    if let Some(begin) = start {
        result.push(begin..input.len());
    }
    Ok(result)
}

fn remove_argument(input: &str, range: Range<usize>) -> String {
    let mut result = input.to_owned();
    result.replace_range(range.clone(), "");
    if range.start > 0 {
        if let Some((index, character)) = result[..range.start].char_indices().next_back() {
            if character.is_whitespace() {
                result.replace_range(index..range.start, "");
            }
        }
    } else if let Some(character) = result.chars().next() {
        if character.is_whitespace() {
            result.replace_range(..character.len_utf8(), "");
        }
    }
    result
}

fn lunar_launcher_running() -> Result<bool, String> {
    let snapshot = unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) };
    if snapshot == INVALID_HANDLE_VALUE {
        return Err("No se pudo comprobar si Lunar Client está abierto.".to_owned());
    }
    let mut entry: PROCESSENTRY32W = unsafe { std::mem::zeroed() };
    entry.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as u32;
    let mut found = false;
    let mut has_entry = unsafe { Process32FirstW(snapshot, &mut entry) } != 0;
    while has_entry {
        let end = entry
            .szExeFile
            .iter()
            .position(|value| *value == 0)
            .unwrap_or(entry.szExeFile.len());
        let name = String::from_utf16_lossy(&entry.szExeFile[..end]);
        if name.eq_ignore_ascii_case("Lunar Client.exe")
            || name.eq_ignore_ascii_case("LunarClient.exe")
        {
            found = true;
            break;
        }
        has_entry = unsafe { Process32NextW(snapshot, &mut entry) } != 0;
    }
    unsafe { CloseHandle(snapshot) };
    Ok(found)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture() -> (tempfile::TempDir, ProfileSetup, PathBuf) {
        let root = tempfile::tempdir().unwrap();
        let database = root.path().join("profiles.db");
        let connection = Connection::open(&database).unwrap();
        connection.execute_batch("CREATE TABLE profiles (id TEXT PRIMARY KEY, name TEXT, type TEXT, major_game_version TEXT, game_version TEXT, loaders TEXT, jvm_arguments TEXT);").unwrap();
        connection.execute("INSERT INTO profiles VALUES ('plain', 'Lunar 1.8.9', 'lunar', '1.8', '1.8.9', '[\"ichor\"]', '-Dhello=world  -Xss2m')", []).unwrap();
        connection.execute("INSERT INTO profiles VALUES ('forge', 'Forge 1.8.9', 'lunar', '1.8', '1.8.9', '[\"ichor\",\"forge\"]', NULL)", []).unwrap();
        let agent_dir = root.path().join("Moo Client Test/agent");
        std::fs::create_dir_all(&agent_dir).unwrap();
        let jar = agent_dir.join(format!("moo-agent-{}.jar", "a".repeat(64)));
        std::fs::write(&jar, b"jar fixture").unwrap();
        let setup = ProfileSetup {
            database,
            agent_dir,
            enforce_idle: false,
        };
        (root, setup, jar)
    }

    fn args(setup: &ProfileSetup, id: &str) -> Option<String> {
        Connection::open(&setup.database)
            .unwrap()
            .query_row(
                "SELECT jvm_arguments FROM profiles WHERE id = ?1",
                [id],
                |r| r.get(0),
            )
            .unwrap()
    }

    #[test]
    fn selects_only_standard_lunar_and_rejects_forge() {
        let (_root, setup, jar) = fixture();
        let profiles = setup.eligible_profiles().unwrap();
        assert_eq!(profiles.len(), 1);
        assert_eq!(profiles[0].id, "plain");
        assert_eq!(setup.selected_standard_profile().unwrap(), "plain");
        assert!(setup.install("forge", &jar).is_err());
        assert_eq!(args(&setup, "forge"), None);
    }

    #[test]
    fn selects_only_a_unique_existing_installation_among_standard_profiles() {
        let (_root, setup, jar) = fixture();
        let db = Connection::open(&setup.database).unwrap();
        db.execute_batch(
            r#"UPDATE profiles SET name = 'MooClient' WHERE id = 'plain';
               INSERT INTO profiles VALUES ('second', NULL, 'lunar', '1.8', '1.8.9', '[ "ichor" ]', NULL);
               INSERT INTO profiles VALUES ('incomplete', 'MooClient', 'lunar', NULL, '1.8.9', NULL, NULL);
               INSERT INTO profiles VALUES ('other', 'MooClient', 'lunar', '1.7', '1.7.10', '["ichor"]', NULL);"#,
        ).unwrap();
        assert!(setup.selected_standard_profile().is_err());
        let original = args(&setup, "plain");
        let old = setup
            .agent_dir
            .join(format!("moo-agent-{}.jar", "b".repeat(64)));
        let other = r#"-Dname="partida número 2"  -javaagent:"C:\Other Mods\other.jar""#;
        db.execute(
            "UPDATE profiles SET jvm_arguments = ?1 WHERE id IN ('second','forge','other')",
            [format!(r#"{other} "-javaagent:{}"  -Xss4m"#, old.display())],
        )
        .unwrap();
        let id = setup.selected_standard_profile().unwrap();
        assert_eq!(id, "second");
        assert_eq!(setup.install(&id, &jar).unwrap(), InstallOutcome::Updated);
        let expected = format!("{other} {}  -Xss4m", setup.agent_argument(&jar).unwrap());
        assert_eq!(args(&setup, &id), Some(expected));
        assert_eq!(args(&setup, "plain"), original);
        assert_eq!(
            setup.install(&id, &jar).unwrap(),
            InstallOutcome::AlreadyInstalled
        );
        db.execute(
            "UPDATE profiles SET jvm_arguments = ?1 WHERE id = 'plain'",
            [setup.agent_argument(&jar).unwrap()],
        )
        .unwrap();
        assert!(setup.selected_standard_profile().is_err());
        db.execute("DELETE FROM profiles WHERE id IN ('plain','second')", [])
            .unwrap();
        assert!(setup.selected_standard_profile().is_err());
    }

    #[test]
    fn accepts_a_fully_quoted_argument_but_never_duplicates_it() {
        let (_root, setup, jar) = fixture();
        let db = Connection::open(&setup.database).unwrap();
        let whole = format!(r#""-javaagent:{}""#, jar.display());
        let update = "UPDATE profiles SET jvm_arguments = ?1 WHERE id = 'plain'";
        db.execute(update, [&whole]).unwrap();
        assert_eq!(
            setup.install("plain", &jar).unwrap(),
            InstallOutcome::AlreadyInstalled
        );
        assert_eq!(args(&setup, "plain").as_deref(), Some(whole.as_str()));
        let duplicate = format!("{whole} {}", setup.agent_argument(&jar).unwrap());
        db.execute(update, [&duplicate]).unwrap();
        assert!(setup.selected_standard_profile().is_err());
        assert!(setup.install("plain", &jar).is_err());
        assert_eq!(args(&setup, "plain"), Some(duplicate));
    }

    #[test]
    fn failed_readback_rolls_back_the_update_and_any_trigger_changes() {
        let (_root, setup, jar) = fixture();
        setup.install("plain", &jar).unwrap();
        let original = args(&setup, "plain");
        let next = setup
            .agent_dir
            .join(format!("moo-agent-{}.jar", "c".repeat(64)));
        std::fs::write(&next, b"test update").unwrap();
        let db = Connection::open(&setup.database).unwrap();
        db.execute_batch(
            "CREATE TRIGGER alter_arguments AFTER UPDATE OF jvm_arguments ON profiles
             WHEN NEW.id = 'plain' AND NEW.jvm_arguments <> 'altered'
             BEGIN
                 UPDATE profiles SET jvm_arguments = 'altered' WHERE id IN ('plain','forge');
             END;",
        )
        .unwrap();
        let error = setup.install("plain", &next).unwrap_err();
        assert!(error.contains("verificación"), "{error}");
        assert_eq!(args(&setup, "plain"), original);
        assert_eq!(args(&setup, "forge"), None);
        db.execute_batch(
            "DROP TRIGGER alter_arguments;
             CREATE TRIGGER ignore_write BEFORE UPDATE OF jvm_arguments ON profiles
             BEGIN SELECT RAISE(IGNORE); END;",
        )
        .unwrap();
        assert!(setup.install("plain", &next).is_err());
        assert_eq!(args(&setup, "plain"), original);
    }

    #[test]
    fn installs_updates_and_removes_only_its_argument() {
        let (_root, setup, jar) = fixture();
        let original = args(&setup, "plain").unwrap();
        assert_eq!(
            setup.install("plain", &jar).unwrap(),
            InstallOutcome::Installed
        );
        assert_eq!(
            setup.install("plain", &jar).unwrap(),
            InstallOutcome::AlreadyInstalled
        );
        let after = args(&setup, "plain").unwrap();
        assert!(after.starts_with(&format!("{original} ")));
        assert!(after.ends_with(&setup.agent_argument(&jar).unwrap()));
        let updated_jar = setup
            .agent_dir
            .join(format!("moo-agent-{}.jar", "b".repeat(64)));
        std::fs::write(&updated_jar, b"another fixture").unwrap();
        assert_eq!(
            setup.install("plain", &updated_jar).unwrap(),
            InstallOutcome::Updated
        );
        assert!(!args(&setup, "plain")
            .unwrap()
            .contains(&jar.to_string_lossy().to_string()));
        assert!(setup.uninstall("plain").unwrap());
        assert_eq!(args(&setup, "plain").as_deref(), Some(original.as_str()));
        assert!(!setup.uninstall("plain").unwrap());
    }

    #[test]
    fn quotes_paths_with_spaces_and_preserves_other_agents() {
        let (_root, setup, jar) = fixture();
        let argument = setup.agent_argument(&jar).unwrap();
        assert_eq!(argument, format!("-javaagent:\"{}\"", jar.display()));
        let other = "-javaagent:\"C:\\Other Mods\\other.jar\" -Dmessage=\"hello world\"";
        let connection = Connection::open(&setup.database).unwrap();
        connection
            .execute(
                "UPDATE profiles SET jvm_arguments = ?1 WHERE id = 'plain'",
                [other],
            )
            .unwrap();
        setup.install("plain", &jar).unwrap();
        setup.uninstall("plain").unwrap();
        assert_eq!(args(&setup, "plain").as_deref(), Some(other));
    }

    #[test]
    fn can_undo_after_profile_changes_without_touching_other_options() {
        let (_root, setup, jar) = fixture();
        let original = "-Dcustom=one  \t";
        let connection = Connection::open(&setup.database).unwrap();
        connection
            .execute(
                "UPDATE profiles SET jvm_arguments = ?1 WHERE id = 'plain'",
                [original],
            )
            .unwrap();
        setup.install("plain", &jar).unwrap();
        connection
            .execute(
                "UPDATE profiles SET loaders = '[\"ichor\",\"forge\"]' WHERE id = 'plain'",
                [],
            )
            .unwrap();
        assert!(setup.install("plain", &jar).is_err());
        assert!(setup.uninstall("plain").unwrap());
        assert_eq!(args(&setup, "plain").as_deref(), Some(original));
    }
}
