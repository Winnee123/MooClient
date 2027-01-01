//! Agent artifact and heartbeat handling for the independent Lunar bridge.
//! Installing the agent in a Lunar profile is deliberately a separate step.

use moo_core::{HudProtocol, BRIDGE_PROTOCOL};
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
    Paused,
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
            "paused" => Self::Paused,
            "error_mapping_or_schedule" => Self::ErrorMappingOrSchedule,
            "error_tick" => Self::ErrorTick,
            "stopped" => Self::Stopped,
            _ => return None,
        })
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct BridgeStatus {
    pub protocol: u32,
    pub state: BridgeState,
    pub pid: u32,
    pub updated_ms: u64,
    pub world_ticks: u64,
    pub aim_applied: u64,
    pub jump_applied: u64,
}

impl BridgeStatus {
    pub fn parse(text: &str) -> Option<Self> {
        let mut protocol = None;
        let mut movement = None;
        let mut modules = None;
        let mut state = None;
        let mut pid = None;
        let mut updated_ms = None;
        let mut world_ticks = None;
        let mut aim_applied = None;
        let mut jump_applied = None;
        for line in text.lines() {
            let (key, value) = line.split_once('=')?;
            match key {
                "protocol" if protocol.is_none() => {
                    protocol = Some(value.parse::<u32>().ok().filter(|&version| version > 0)?)
                }
                "modules" if modules.is_none() => modules = Some(value.parse::<u32>().ok()?),
                "movement" if movement.is_none() => {
                    movement = Some(value.parse::<u8>().ok().filter(|&flags| flags <= 3)?)
                }
                "state" if state.is_none() => state = Some(BridgeState::parse(value)?),
                "pid" if pid.is_none() => pid = Some(value.parse().ok()?),
                "updated_ms" if updated_ms.is_none() => updated_ms = Some(value.parse().ok()?),
                "world_ticks" if world_ticks.is_none() => world_ticks = Some(value.parse().ok()?),
                "aim_applied" if aim_applied.is_none() => aim_applied = Some(value.parse().ok()?),
                "jump_applied" if jump_applied.is_none() => {
                    jump_applied = Some(value.parse().ok()?)
                }
                _ => return None,
            }
        }
        if matches!(protocol, Some(3..=BRIDGE_PROTOCOL)) != movement.is_some()
            || (!matches!(protocol, Some(6..=BRIDGE_PROTOCOL))
                && modules.is_some_and(|v| v > i32::MAX as u32))
            || matches!(protocol, Some(4..=BRIDGE_PROTOCOL)) != modules.is_some()
        {
            return None;
        }
        Some(Self {
            // Original agents published the same counters without a version.
            protocol: protocol.unwrap_or(1),
            state: state?,
            pid: pid?,
            updated_ms: updated_ms?,
            world_ticks: world_ticks?,
            aim_applied: aim_applied?,
            jump_applied: jump_applied?,
        })
    }

    pub fn fresh_for_game(self, now_ms: u64, game_pids: &[u32]) -> bool {
        self.pid != 0
            && game_pids.contains(&self.pid)
            && self.updated_ms <= now_ms.saturating_add(2_000)
            && now_ms.saturating_sub(self.updated_ms) <= HEARTBEAT_MAX_AGE_MS
    }

    pub fn outdated(self, now_ms: u64, game_pids: &[u32]) -> bool {
        self.protocol < BRIDGE_PROTOCOL
            && HudProtocol::for_version(self.protocol) == HudProtocol::Unsupported
            && self.state != BridgeState::Stopped
            && self.fresh_for_game(now_ms, game_pids)
    }

    pub fn ready_since(self, selected_ms: u64, now_ms: u64, game_pids: &[u32]) -> bool {
        HudProtocol::for_version(self.protocol) != HudProtocol::Unsupported
            && matches!(self.state, BridgeState::Ready | BridgeState::Paused)
            && self.world_ticks > 0
            && self.updated_ms >= selected_ms
            && self.fresh_for_game(now_ms, game_pids)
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

    const LEGACY: &str =
        "state=ready\npid=42\nupdated_ms=1000\nworld_ticks=4\naim_applied=2\njump_applied=1\n";

    #[test]
    fn parses_ready_heartbeat_and_rejects_stale_or_incomplete() {
        let text = format!("protocol={BRIDGE_PROTOCOL}\nmovement=3\nmodules=65\n{LEGACY}");
        assert!(BridgeStatus::parse(&text.replace("modules=65", "modules=4294967295")).is_some());
        assert!(BridgeStatus::parse(&text.replace("modules=65", "modules=4294967296")).is_none());
        let status = BridgeStatus::parse(&text).unwrap();
        assert_eq!(status.protocol, BRIDGE_PROTOCOL);
        assert!(!status.outdated(1005, &[42]));
        assert_eq!(status.aim_applied, 2);
        assert!(status.ready_since(900, 1005, &[42]));
        let paused = BridgeStatus::parse(&text.replace("state=ready", "state=paused")).unwrap();
        assert!(paused.ready_since(900, 1005, &[42]));
        assert!(!status.ready_since(900, 1005, &[7]));
        assert!(!status.ready_since(1001, 1005, &[42]));
        assert!(!status.ready_since(900, 11_001, &[42]));
        assert!(BridgeStatus::parse("state=ready\nupdated_ms=1000").is_none());
        assert!(BridgeStatus::parse(&format!("{text}state=ready\n")).is_none());
    }

    #[test]
    fn version_five_stays_connected_only_for_a_live_matching_world() {
        let text = format!("protocol=5\nmovement=3\nmodules=536641533\n{LEGACY}");
        let status = BridgeStatus::parse(&text).unwrap();
        assert!(!status.outdated(1005, &[42]));
        assert!(status.ready_since(900, 1005, &[42]));
        assert!(!status.ready_since(900, 1005, &[43]));
        assert!(!status.ready_since(900, 11001, &[42]));
        for state in [
            "stopped",
            "waiting_world",
            "mapped",
            "error_tick",
            "error_mapping_or_schedule",
        ] {
            let status = BridgeStatus::parse(&text.replace("ready", state)).unwrap();
            assert!(!status.ready_since(900, 1005, &[42]), "{state}");
        }
    }
    #[test]
    fn old_agent_needs_restart_only_for_a_fresh_matching_game() {
        let waiting = LEGACY
            .replace("ready", "waiting_world")
            .replace("world_ticks=4", "world_ticks=0");
        for text in [LEGACY.to_owned(), format!("protocol=1\n{waiting}")] {
            let status = BridgeStatus::parse(&text).unwrap();
            assert_eq!(status.protocol, 1);
            assert!(!status.ready_since(900, 1005, &[42]));
            assert!(status.outdated(1005, &[42]));
            assert!(!status.outdated(1005, &[7]));
            assert!(!status.outdated(11_001, &[42]));
            assert!(!BridgeStatus { pid: 0, ..status }.outdated(1005, &[0]));
            assert!(!BridgeStatus {
                updated_ms: 3006,
                ..status
            }
            .outdated(1005, &[42]));
        }
    }

    #[test]
    fn rejects_bad_protocol_and_does_not_assume_future_compatibility() {
        for prefix in ["protocol=0\n", "protocol=x\n", "protocol=1\nprotocol=2\n"] {
            assert!(BridgeStatus::parse(&format!("{prefix}{LEGACY}")).is_none());
        }
        let previous = BridgeStatus::parse(&format!("protocol=2\n{LEGACY}")).unwrap();
        assert!(previous.outdated(1005, &[42]));
        assert!(BridgeStatus::parse(&format!("protocol=3\n{LEGACY}")).is_none());
        assert!(BridgeStatus::parse(&format!("protocol=3\nmovement=4\n{LEGACY}")).is_none());
        assert!(BridgeStatus::parse(&format!("protocol=4\nmovement=3\n{LEGACY}")).is_none());
        assert!(
            BridgeStatus::parse(&format!("protocol=3\nmovement=3\n{LEGACY}"))
                .unwrap()
                .protocol
                < BRIDGE_PROTOCOL
        );
        assert!(
            BridgeStatus::parse(&format!("protocol=4\nmovement=3\nmodules=65\n{LEGACY}"))
                .unwrap()
                .outdated(1005, &[42])
        );
        assert!(BridgeStatus::parse(&format!("protocol=5\nmovement=3\n{LEGACY}")).is_none());
        assert!(BridgeStatus::parse(&format!("protocol=6\nmovement=3\n{LEGACY}")).is_none());
        let future = BridgeStatus::parse(&format!("protocol=8\n{LEGACY}")).unwrap();
        assert!(!future.ready_since(900, 1005, &[42]));
        assert!(!future.outdated(1005, &[42]));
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
