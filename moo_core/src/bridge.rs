//! Estado publicado por el agente del juego para la ventana Lunar activa.

use std::{
    fs, io,
    path::PathBuf,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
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
    let mut compatible = false;
    let (mut aim_applied, mut jump_applied) = (None, None);
    for line in text.lines() {
        let Some((key, value)) = line.split_once('=') else {
            return false;
        };
        match key {
            "protocol" if !compatible && value == "2" => compatible = true,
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
    compatible
        && state == Some("ready")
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

/// Los permisos pertenecen al HUD de la partida en primer plano. Nunca se
/// recuperan de config.json ni se renuevan desde un hilo independiente.
#[derive(Default)]
pub(crate) struct HudSession {
    path: Option<PathBuf>,
    last: Option<(u32, bool, bool, Instant)>,
}

impl HudSession {
    pub(crate) fn publish(
        &mut self,
        game: u32,
        aim: bool,
        jump: bool,
        now: Instant,
    ) -> io::Result<()> {
        if game == 0 || !(aim || jump) {
            return self.stop();
        }
        if let Some((prev_game, prev_aim, prev_jump, sent)) = self.last {
            if (game, aim, jump) == (prev_game, prev_aim, prev_jump)
                && now.duration_since(sent) < Duration::from_millis(250)
            {
                return Ok(());
            }
        }
        if self.path.is_none() {
            let local = std::env::var_os("LOCALAPPDATA")
                .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "LOCALAPPDATA"))?;
            self.path = Some(PathBuf::from(local).join("MooClient/session.status"));
        }
        self.write(game, aim, jump)?;
        self.last = Some((game, aim, jump, now));
        Ok(())
    }

    fn write(&self, game: u32, aim: bool, jump: bool) -> io::Result<()> {
        let Some(path) = &self.path else {
            return Ok(());
        };
        super::escribir_archivo(
            path,
            &format!(
                "active={}\npid={}\ngame_pid={game}\naim={}\njump={}\nupdated_ms={}\n",
                u8::from(aim || jump),
                std::process::id(),
                u8::from(aim),
                u8::from(jump),
                epoch_ms()
            ),
        )
    }

    pub(crate) fn stop(&mut self) -> io::Result<()> {
        if self.last.is_some() {
            if let Some(path) = &self.path {
                let owner = format!("pid={}", std::process::id());
                match fs::read_to_string(path) {
                    Ok(text) if text.lines().any(|line| line == owner) => {
                        self.write(0, false, false)?;
                    }
                    Ok(_) => {}
                    Err(e) if e.kind() == io::ErrorKind::NotFound => {}
                    Err(e) => return Err(e),
                }
            }
            self.last = None;
        }
        Ok(())
    }
}

impl Drop for HudSession {
    fn drop(&mut self) {
        let _ = self.stop();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const STATUS: &str =
        "protocol=2\nstate=ready\npid=1234\nupdated_ms=10000\nworld_ticks=2\naim_applied=0\njump_applied=0\n";

    #[test]
    fn exige_estado_reciente_del_proceso_y_del_mundo_actual() {
        assert!(ready_status(STATUS, 1234, 10_001));
        assert!(!ready_status(
            STATUS.trim_start_matches("protocol=2\n"),
            1234,
            10_001
        ));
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

    #[test]
    fn permisos_pertenecen_a_una_partida_y_se_apagan_al_cerrar_el_hud() {
        let path =
            std::env::temp_dir().join(format!("moo-hud-session-{}.status", std::process::id()));
        let now = Instant::now();
        let mut hud = HudSession {
            path: Some(path.clone()),
            last: None,
        };
        hud.publish(123, true, false, now).unwrap();
        assert!(fs::read_to_string(&path)
            .unwrap()
            .contains("game_pid=123\naim=1\njump=0\n"));
        hud.publish(123, false, true, now).unwrap();
        assert!(fs::read_to_string(&path)
            .unwrap()
            .contains("game_pid=123\naim=0\njump=1\n"));
        drop(hud);
        assert!(fs::read_to_string(&path).unwrap().starts_with("active=0\n"));
        let mut newer = HudSession {
            path: Some(path.clone()),
            last: None,
        };
        newer.publish(456, true, true, now).unwrap();
        fs::remove_file(&path).unwrap();
        newer.stop().unwrap();
        assert!(newer.last.is_none());
        newer.publish(456, true, true, now).unwrap();
        assert!(path.is_file());
        fs::write(&path, "active=1\npid=999999999\n").unwrap();
        drop(newer);
        assert_eq!(
            fs::read_to_string(&path).unwrap(),
            "active=1\npid=999999999\n"
        );
        fs::remove_file(path).unwrap();
    }
}
