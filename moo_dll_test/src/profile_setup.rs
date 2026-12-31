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
            .query_map([], |row| {
                Ok(ProfileRow {
                    id: row.get(0)?,
                    name: row.get(1)?,
                    kind: row.get(2)?,
                    major_version: row.get(3)?,
                    game_version: row.get(4)?,
                    loaders: row.get(5)?,
                    jvm_arguments: row.get(6)?,
                })
            })
            .map_err(db_error)?;
        let mut profiles = Vec::new();
        for row in rows {
            let row = row.map_err(db_error)?;
            if !row.is_standard_lunar_189() {
                continue;
            }
            let managed =
                managed_ranges(row.jvm_arguments.as_deref().unwrap_or(""), &self.agent_dir)?;
            profiles.push(EligibleProfile {
                id: row.id,
                name: row.name,
                game_version: row.game_version,
                agent_installed: !managed.is_empty(),
            });
        }
        Ok(profiles)
    }

    /// Appends or updates only MooClient's -javaagent argument on the selected profile.
    pub fn install(&self, profile_id: &str, jar_path: &Path) -> Result<InstallOutcome, String> {
        self.ensure_idle()?;
        let argument = self.agent_argument(jar_path)?;
        let mut connection = self.connect(OpenFlags::SQLITE_OPEN_READ_WRITE)?;
        let transaction = connection
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(db_error)?;
        let profile = read_profile(&transaction, profile_id)?;
        if !profile.is_standard_lunar_189() {
            return Err("El perfil seleccionado no es Lunar 1.8.9 estándar sin Forge.".to_owned());
        }
        let old = profile.jvm_arguments.unwrap_or_default();
        let managed = managed_ranges(&old, &self.agent_dir)?;
        let (next, outcome) = match managed.as_slice() {
            [] if old.is_empty() => (argument, InstallOutcome::Installed),
            [] => (format!("{old} {argument}"), InstallOutcome::Installed),
            [range] if old[range.clone()] == argument => (old, InstallOutcome::AlreadyInstalled),
            [range] => {
                let mut updated = old;
                updated.replace_range(range.clone(), &argument);
                (updated, InstallOutcome::Updated)
            }
            _ => {
                return Err(
                    "El perfil contiene varios agentes de MooClient; revisa sus argumentos JVM."
                        .to_owned(),
                )
            }
        };
        if outcome != InstallOutcome::AlreadyInstalled {
            transaction
                .execute(
                    "UPDATE profiles SET jvm_arguments = ?1 WHERE id = ?2",
                    params![next, profile_id],
                )
                .map_err(db_error)?;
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
        let managed = managed_ranges(&old, &self.agent_dir)?;
        let removed =
            match managed.as_slice() {
                [] => false,
                [range] => {
                    let next = remove_argument(&old, range.clone());
                    transaction
                        .execute(
                            "UPDATE profiles SET jvm_arguments = ?1 WHERE id = ?2",
                            params![if next.is_empty() { None } else { Some(next) }, profile_id],
                        )
                        .map_err(db_error)?;
                    true
                }
                _ => return Err(
                    "El perfil contiene varios agentes de MooClient; revisa sus argumentos JVM."
                        .to_owned(),
                ),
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

struct ProfileRow {
    id: String,
    name: String,
    kind: String,
    major_version: String,
    game_version: String,
    loaders: String,
    jvm_arguments: Option<String>,
}

impl ProfileRow {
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
            |row| Ok(ProfileRow {
                id: row.get(0)?, name: row.get(1)?, kind: row.get(2)?,
                major_version: row.get(3)?, game_version: row.get(4)?,
                loaders: row.get(5)?, jvm_arguments: row.get(6)?,
            }),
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

fn managed_ranges(input: &str, agent_dir: &Path) -> Result<Vec<Range<usize>>, String> {
    let dir = agent_dir
        .to_str()
        .ok_or_else(|| "La ruta del agente no es Unicode válido.".to_owned())?;
    let prefix = format!(
        "{}\\",
        dir.trim_end_matches(['\\', '/'])
            .replace('/', "\\")
            .to_lowercase()
    );
    let mut result = Vec::new();
    for range in argument_ranges(input)? {
        let raw = &input[range.clone()];
        let Some(path) = raw.strip_prefix("-javaagent:") else {
            continue;
        };
        let path = path
            .strip_prefix('"')
            .and_then(|p| p.strip_suffix('"'))
            .unwrap_or(path);
        if path.contains('"') {
            continue;
        }
        let normalized = path.replace('/', "\\").to_lowercase();
        if let Some(filename) = normalized.strip_prefix(&prefix) {
            if !filename.contains('\\') && is_moo_jar_name(filename) {
                result.push(range);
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
        assert!(setup.install("forge", &jar).is_err());
        assert_eq!(args(&setup, "forge"), None);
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
