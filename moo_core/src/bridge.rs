//! Estado publicado por el agente del juego para la ventana Lunar activa.

use std::{
    fs,
    path::PathBuf,
    time::{SystemTime, UNIX_EPOCH},
};

const MAX_STATUS_BYTES: u64 = 4096;
const MAX_AGE_MS: u64 = 10_000;

fn epoch_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| {
            elapsed.as_millis().min(u64::MAX as u128) as u64
        })
}

fn ready_status(text: &str, expected_pid: u32, now_ms: u64) -> bool {
    if expected_pid == 0 {
        return false;
    }
    let (mut state, mut pid, mut updated_ms, mut world_ticks) = (None, None, None, None);
    let (mut aim_applied, mut jump_applied) = (None, None);
    for line in text.lines() {
        let Some((key, value)) = line.split_once('=') else {
            return false;
        };
        match key {
            "state" if state.is_none() => state = Some(value),
            "pid" if pid.is_none() => {
                pid = Some(match value.parse::<u32>() {
                    Ok(value) => value,
                    Err(_) => return false,
                })
            }
            "updated_ms" if updated_ms.is_none() => {
                updated_ms = Some(match value.parse::<u64>() {
                    Ok(value) => value,
                    Err(_) => return false,
                })
            }
            "world_ticks" if world_ticks.is_none() => {
                world_ticks = Some(match value.parse::<u64>() {
                    Ok(value) => value,
                    Err(_) => return false,
                })
            }
            "aim_applied" if aim_applied.is_none() => {
                aim_applied = Some(match value.parse::<u64>() {
                    Ok(value) => value,
                    Err(_) => return false,
                })
            }
            "jump_applied" if jump_applied.is_none() => {
                jump_applied = Some(match value.parse::<u64>() {
                    Ok(value) => value,
                    Err(_) => return false,
                })
            }
            _ => return false,
        }
    }
    let Some(updated_ms) = updated_ms else {
        return false;
    };
    state == Some("ready")
        && pid == Some(expected_pid)
        && world_ticks.is_some_and(|ticks| ticks > 0)
        && aim_applied.is_some()
        && jump_applied.is_some()
        && updated_ms <= now_ms.saturating_add(2_000)
        && now_ms.saturating_sub(updated_ms) <= MAX_AGE_MS
}

pub(crate) fn ready_for_pid(pid: u32) -> bool {
    let Some(root) = std::env::var_os("LOCALAPPDATA") else {
        return false;
    };
    let path = PathBuf::from(root).join("MooClient").join("bridge.status");
    let Ok(metadata) = fs::metadata(&path) else {
        return false;
    };
    if !metadata.is_file() || metadata.len() > MAX_STATUS_BYTES {
        return false;
    }
    fs::read_to_string(path).is_ok_and(|status| ready_status(&status, pid, epoch_ms()))
}

#[cfg(test)]
mod tests {
    use super::*;

    const STATUS: &str =
        "state=ready\npid=1234\nupdated_ms=10000\nworld_ticks=2\naim_applied=0\njump_applied=0\n";

    #[test]
    fn exige_estado_reciente_del_proceso_y_del_mundo_actual() {
        assert!(ready_status(STATUS, 1234, 10_001));
        assert!(!ready_status(STATUS, 1235, 10_001));
        assert!(!ready_status(STATUS, 0, 10_001));
        assert!(!ready_status(STATUS, 1234, 20_001));
        assert!(!ready_status(STATUS, 1234, 7_999));
        assert!(!ready_status(
            &STATUS.replace("state=ready", "state=waiting_world"),
            1234,
            10_001
        ));
        assert!(!ready_status(
            &STATUS.replace("world_ticks=2", "world_ticks=0"),
            1234,
            10_001
        ));
    }

    #[test]
    fn rechaza_estado_incompleto_duplicado_o_malformado() {
        assert!(!ready_status(
            &STATUS.replace("pid=1234\n", ""),
            1234,
            10_001
        ));
        assert!(!ready_status(
            &STATUS.replace("aim_applied=0\n", ""),
            1234,
            10_001
        ));
        assert!(!ready_status(
            &format!("{STATUS}state=ready\n"),
            1234,
            10_001
        ));
        assert!(!ready_status(
            &STATUS.replace("pid=1234", "pid=invalid"),
            1234,
            10_001
        ));
        assert!(!ready_status(
            &STATUS.replace("pid=1234", "pid=invalid\npid=1234"),
            1234,
            10_001
        ));
    }
}
