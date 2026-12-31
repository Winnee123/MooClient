//! Agent artifact and heartbeat handling for the independent Lunar bridge.
//! Installing the agent in a Lunar profile is deliberately a separate step.

use sha2::{Digest, Sha256};
use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

#[cfg(moo_agent_bundle)]
const AGENT_JAR: &[u8] = include_bytes!(env!("MOO_AGENT_BUNDLE"));
#[cfg(not(moo_agent_bundle))]
const AGENT_JAR: &[u8] = &[];

const MAX_STATUS_BYTES: u64 = 4096;
const HEARTBEAT_MAX_AGE_MS: u64 = 10_000;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum BridgeState {
    WaitingGame,
    Mapped,
    WaitingWorld,
    Ready,
    ErrorMappingOrSchedule,
    ErrorTick,
    Stopped,
}

impl BridgeState {
    fn parse(value: &str) -> Option<Self> {
        Some(match value {
            "waiting_game" => Self::WaitingGame,
            "mapped" => Self::Mapped,
            "waiting_world" => Self::WaitingWorld,
            "ready" => Self::Ready,
            "error_mapping_or_schedule" => Self::ErrorMappingOrSchedule,
            "error_tick" => Self::ErrorTick,
            "stopped" => Self::Stopped,
            _ => return None,
        })
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct BridgeStatus {
    pub state: BridgeState,
    pub pid: u32,
    pub updated_ms: u64,
    pub world_ticks: u64,
    pub aim_applied: u64,
    pub jump_applied: u64,
}

impl BridgeStatus {
    pub fn parse(text: &str) -> Option<Self> {
        let mut state = None;
        let mut pid = None;
        let mut updated_ms = None;
        let mut world_ticks = None;
        let mut aim_applied = None;
        let mut jump_applied = None;
        for line in text.lines() {
            let (key, value) = line.split_once('=')?;
            match key {
                "state" if state.is_none() => state = BridgeState::parse(value),
                "pid" if pid.is_none() => pid = value.parse().ok(),
                "updated_ms" if updated_ms.is_none() => updated_ms = value.parse().ok(),
                "world_ticks" if world_ticks.is_none() => world_ticks = value.parse().ok(),
                "aim_applied" if aim_applied.is_none() => aim_applied = value.parse().ok(),
                "jump_applied" if jump_applied.is_none() => jump_applied = value.parse().ok(),
                _ => return None,
            }
        }
        Some(Self {
            state: state?,
            pid: pid?,
            updated_ms: updated_ms?,
            world_ticks: world_ticks?,
            aim_applied: aim_applied?,
            jump_applied: jump_applied?,
        })
    }

    pub fn ready_since(self, selected_ms: u64, now_ms: u64, game_pids: &[u32]) -> bool {
        self.state == BridgeState::Ready
            && self.pid != 0
            && game_pids.contains(&self.pid)
            && self.world_ticks > 0
            && self.updated_ms >= selected_ms
            && self.updated_ms <= now_ms.saturating_add(2_000)
            && now_ms.saturating_sub(self.updated_ms) <= HEARTBEAT_MAX_AGE_MS
    }
}

pub fn epoch_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |duration| {
            duration.as_millis().min(u64::MAX as u128) as u64
        })
}

fn local_root() -> Result<PathBuf, String> {
    std::env::var_os("LOCALAPPDATA")
        .map(|value| PathBuf::from(value).join("MooClient"))
        .ok_or_else(|| "No se encontró LOCALAPPDATA.".to_owned())
}

pub fn read_local_status() -> Option<BridgeStatus> {
    let path = local_root().ok()?.join("bridge.status");
    let metadata = fs::metadata(&path).ok()?;
    if metadata.len() > MAX_STATUS_BYTES {
        return None;
    }
    BridgeStatus::parse(&fs::read_to_string(path).ok()?)
}

pub fn bundle_available() -> bool {
    !AGENT_JAR.is_empty()
}

/// Extracts only the compiled-in JAR; it never touches a Lunar profile.
#[allow(dead_code)]
pub fn extract_local_bundle() -> Result<PathBuf, String> {
    extract_bundle_into(&local_root()?, AGENT_JAR)
}

fn extract_bundle_into(root: &Path, bytes: &[u8]) -> Result<PathBuf, String> {
    if bytes.is_empty() {
        return Err("Esta compilación no incluye el agente de MooClient.".to_owned());
    }
    let hash = format!("{:x}", Sha256::digest(bytes));
    let directory = root.join("agent");
    fs::create_dir_all(&directory).map_err(|error| error.to_string())?;
    let path = directory.join(format!("moo-agent-{hash}.jar"));
    if path.exists() {
        return if same_file_bytes(&path, bytes)? {
            Ok(path)
        } else {
            Err("El agente instalado no coincide con el integrado en MooClient.".to_owned())
        };
    }
    let mut temporary =
        tempfile::NamedTempFile::new_in(&directory).map_err(|error| error.to_string())?;
    temporary
        .write_all(bytes)
        .and_then(|_| temporary.flush())
        .map_err(|error| error.to_string())?;
    match temporary.persist_noclobber(&path) {
        Ok(_) => Ok(path),
        Err(error) if path.is_file() => {
            if same_file_bytes(&path, bytes)? {
                Ok(path)
            } else {
                Err(error.error.to_string())
            }
        }
        Err(error) => Err(error.error.to_string()),
    }
}

fn same_file_bytes(path: &Path, bytes: &[u8]) -> Result<bool, String> {
    let size = fs::metadata(path).map_err(|error| error.to_string())?.len();
    if size != bytes.len() as u64 {
        return Ok(false);
    }
    let current = fs::read(path).map_err(|error| error.to_string())?;
    Ok(Sha256::digest(&current) == Sha256::digest(bytes))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_ready_heartbeat_and_rejects_stale_or_incomplete() {
        let text = "state=ready\npid=42\nupdated_ms=1000\nworld_ticks=4\naim_applied=2\njump_applied=1\n";
        let status = BridgeStatus::parse(text).unwrap();
        assert_eq!(status.aim_applied, 2);
        assert!(status.ready_since(900, 1005, &[42]));
        assert!(!status.ready_since(900, 1005, &[7]));
        assert!(!status.ready_since(1001, 1005, &[42]));
        assert!(!status.ready_since(900, 11_001, &[42]));
        assert!(BridgeStatus::parse("state=ready\nupdated_ms=1000").is_none());
        assert!(BridgeStatus::parse(&format!("{text}state=ready\n")).is_none());
    }

    #[test]
    fn extracts_embedded_bytes_idempotently_and_detects_corruption() {
        let directory = tempfile::tempdir().unwrap();
        let bytes = b"agent fixture";
        let path = extract_bundle_into(directory.path(), bytes).unwrap();
        assert_eq!(fs::read(&path).unwrap(), bytes);
        assert_eq!(extract_bundle_into(directory.path(), bytes).unwrap(), path);
        fs::write(&path, b"tampered").unwrap();
        assert!(extract_bundle_into(directory.path(), bytes).is_err());
        assert!(extract_bundle_into(directory.path(), b"").is_err());
    }
}
