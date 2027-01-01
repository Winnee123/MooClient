//! Estado publicado por el agente del juego para la ventana Lunar activa.

use std::{
    fs, io,
    path::PathBuf,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

const MAX_STATUS_BYTES: u64 = 4096;
const MAX_AGE_MS: u64 = 10_000;

// Shared by the launcher and HUD. A version is usable only when its
// corresponding frame layout is understood.
pub const BRIDGE_PROTOCOL: u32 = 7;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum HudProtocol {
    #[default]
    Unsupported,
    Basic,
    Detailed,
    /// Same frame data as v6, plus live module preferences.
    WithPreferences,
}

impl HudProtocol {
    pub fn for_version(protocol: u32) -> Self {
        match protocol {
            5 => Self::Basic,
            6 => Self::Detailed,
            BRIDGE_PROTOCOL => Self::WithPreferences,
            _ => Self::Unsupported,
        }
    }
}

pub(crate) fn epoch_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| {
            elapsed.as_millis().min(u64::MAX as u128) as u64
        })
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Features {
    pub silent: bool,
    pub sprint: bool,
    pub no_jump_delay: bool,
    pub paused: bool,
    pub hud: HudProtocol,
    pub modules: Option<u32>,
}

fn capabilities(text: &str, expected_pid: u32, now_ms: u64) -> Option<Features> {
    if expected_pid == 0 {
        return None;
    }
    let (mut state, mut pid, mut updated_ms, mut world_ticks) = (None, None, None, None);
    let mut protocol = None;
    let mut movement = None;
    let mut modules = None;
    let (mut aim_applied, mut jump_applied) = (None, None);
    for line in text.lines() {
        let Some((key, value)) = line.split_once('=') else {
            return None;
        };
        match key {
            "protocol" if protocol.is_none() => protocol = Some(value),
            "modules" if modules.is_none() => modules = Some(value.parse::<u32>().ok()?),
            "movement" if movement.is_none() => movement = Some(value.parse::<u8>().ok()?),
            "state" if state.is_none() => state = Some(value),
            "pid" if pid.is_none() => {
                pid = Some(match value.parse::<u32>() {
                    Ok(value) => value,
                    Err(_) => return None,
                })
            }
            "updated_ms" if updated_ms.is_none() => {
                updated_ms = Some(match value.parse::<u64>() {
                    Ok(value) => value,
                    Err(_) => return None,
                })
            }
            "world_ticks" if world_ticks.is_none() => {
                world_ticks = Some(match value.parse::<u64>() {
                    Ok(value) => value,
                    Err(_) => return None,
                })
            }
            "aim_applied" if aim_applied.is_none() => {
                aim_applied = Some(match value.parse::<u64>() {
                    Ok(value) => value,
                    Err(_) => return None,
                })
            }
            "jump_applied" if jump_applied.is_none() => {
                jump_applied = Some(match value.parse::<u64>() {
                    Ok(value) => value,
                    Err(_) => return None,
                })
            }
            _ => return None,
        }
    }
    let Some(updated_ms) = updated_ms else {
        return None;
    };
    if !matches!(protocol, Some("6" | "7")) && modules.is_some_and(|v| v > i32::MAX as u32) {
        return None;
    }
    let features = match (protocol, movement) {
        (Some("2"), None) if modules.is_none() => Features::default(),
        (Some(version @ ("3" | "4" | "5" | "6" | "7")), Some(flags @ 0..=3))
            if (version != "3") == modules.is_some() =>
        {
            Features {
                modules,
                hud: HudProtocol::for_version(version.parse().ok()?),
                silent: true,
                sprint: flags & 1 != 0,
                no_jump_delay: flags & 2 != 0,
                paused: state == Some("paused"),
            }
        }
        _ => return None,
    };
    ((state == Some("ready") || features.paused)
        && pid == Some(expected_pid)
        && world_ticks.is_some_and(|ticks| ticks > 0)
        && aim_applied.is_some()
        && jump_applied.is_some()
        && updated_ms <= now_ms.saturating_add(2_000)
        && now_ms.saturating_sub(updated_ms) <= MAX_AGE_MS)
        .then_some(features)
}

#[cfg(test)]
fn ready_status(text: &str, expected_pid: u32, now_ms: u64) -> bool {
    capabilities(text, expected_pid, now_ms).is_some()
}

#[derive(Default)]
pub(crate) struct Report {
    pub detected: bool,
    pub ready: Option<Features>,
    pub reason: Option<&'static str>,
}

impl Report {
    pub(crate) fn parse(text: &str, pid: u32, now_ms: u64) -> Self {
        // Una pantalla de inicio del cliente conectado no equivale a un
        // cliente sin agente. Bloquear la entrada hasta que cargue el mundo.
        let detected = pid != 0
            && text.lines().any(|line| {
                line.strip_prefix("pid=")
                    .and_then(|p| p.parse::<u32>().ok())
                    == Some(pid)
            });
        let ready = capabilities(text, pid, now_ms);
        let field = |name: &str| text.lines().find_map(|line| line.strip_prefix(name));
        let reason = if !detected || ready.is_some() {
            None
        } else if !field("updated_ms=")
            .and_then(|v| v.parse::<u64>().ok())
            .is_some_and(|ms| {
                ms <= now_ms.saturating_add(2000) && now_ms.saturating_sub(ms) <= MAX_AGE_MS
            })
        {
            Some("stale")
        } else {
            Some(match field("state=") {
                Some("waiting_world") => "join world",
                Some("mapped" | "waiting_game") => "starting",
                Some("stopped") => "stopped",
                Some("error_mapping_or_schedule" | "error_tick") => "bridge error",
                _ => "check bridge",
            })
        };
        Self {
            detected,
            ready,
            reason,
        }
    }
}

pub(crate) fn report(pid: u32) -> Report {
    let Some(root) = std::env::var_os("LOCALAPPDATA") else {
        return Report::default();
    };
    let path = PathBuf::from(root).join("MooClient").join("bridge.status");
    let Ok(metadata) = fs::metadata(&path) else {
        return Report::default();
    };
    if !metadata.is_file() || metadata.len() > MAX_STATUS_BYTES {
        return Report::default();
    }
    fs::read_to_string(path)
        .map(|text| Report::parse(&text, pid, epoch_ms()))
        .unwrap_or_default()
}

/// Los permisos pertenecen al HUD de la partida en primer plano. Nunca se
/// recuperan de config.json ni se renuevan desde un hilo independiente.
#[derive(Default, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Permissions {
    pub aim: bool,
    pub jump: bool,
    pub modules: u32,
    pub sprint: bool,
    pub no_jump_delay: bool,
}

#[derive(Default)]
pub(crate) struct HudSession {
    path: Option<PathBuf>,
    last: Option<(u32, Permissions, Instant)>,
}

impl HudSession {
    #[cfg(test)]
    pub(crate) fn isolated(path: PathBuf) -> Self {
        Self {
            path: Some(path),
            last: None,
        }
    }

    pub(crate) fn publish(
        &mut self,
        game: u32,
        permissions: Permissions,
        now: Instant,
    ) -> io::Result<()> {
        if game == 0 || permissions == Permissions::default() {
            return self.stop();
        }
        if let Some((prev_game, previous, sent)) = self.last {
            if game == prev_game
                && permissions == previous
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
        self.write(game, permissions)?;
        self.last = Some((game, permissions, now));
        Ok(())
    }

    fn write(&self, game: u32, permissions: Permissions) -> io::Result<()> {
        let Some(path) = &self.path else {
            return Ok(());
        };
        let Permissions {
            aim,
            jump,
            sprint,
            no_jump_delay,
            modules,
        } = permissions;
        // Sin opciones de movimiento, conserva el formato que acepta el agente v2.
        let mut extra = if sprint || no_jump_delay {
            format!(
                "sprint={}\nno_jump_delay={}\n",
                u8::from(sprint),
                u8::from(no_jump_delay)
            )
        } else {
            String::new()
        };
        if modules != 0 {
            extra.push_str(&format!("modules={modules}\n"));
        }
        super::escribir_archivo(
            path,
            &format!(
                "active={}\npid={}\ngame_pid={game}\naim={}\njump={}\n{extra}updated_ms={}\n",
                u8::from(permissions != Permissions::default()),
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
                        self.write(0, Permissions::default())?;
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
    fn el_menu_previo_al_primer_mundo_bloquea_solo_la_ventana_correspondiente() {
        let esperando = STATUS
            .replace("state=ready", "state=waiting_world")
            .replace("world_ticks=2", "world_ticks=0");
        let reporte = Report::parse(&esperando, 1234, 10001);
        assert!(reporte.detected && reporte.ready.is_none());
        assert!(!Report::parse(&esperando, 1235, 10001).detected);
    }

    #[test]
    fn v2_solo_aim_y_jump_y_v3_confirma_cada_funcion_de_movimiento() {
        assert_eq!(capabilities(STATUS, 1234, 10001), Some(Features::default()));
        let v3 = STATUS.replace("protocol=2", "protocol=3\nmovement=1");
        assert_eq!(
            capabilities(&v3, 1234, 10001),
            Some(Features {
                silent: true,
                sprint: true,
                no_jump_delay: false,
                paused: false,
                modules: None,
                hud: HudProtocol::Unsupported,
            })
        );
        let v4 = v3.replace("protocol=3", "protocol=4\nmodules=67108865");
        assert_eq!(
            capabilities(&v4, 1234, 10001).unwrap().modules,
            Some(67108865)
        );
        for bad in [
            v3.replace("protocol=3", "protocol=4"),
            format!("{v4}modules=0\n"),
            format!("{v3}modules=1\n"),
            v4.replace("67108865", "2147483648"),
        ] {
            assert!(capabilities(&bad, 1234, 10001).is_none());
        }
        let v5 = v4.replace("protocol=4", "protocol=5");
        let v6 = v5.replace("protocol=5", "protocol=6");
        let v7 = v6.replace("protocol=6", "protocol=7");
        assert_eq!(
            capabilities(&v7, 1234, 10001).unwrap().hud,
            HudProtocol::WithPreferences
        );
        assert!(capabilities(&v7.replace("67108865", "4294967295"), 1234, 10001).is_some());
        assert!(capabilities(&v7.replace("protocol=7", "protocol=8"), 1234, 10001).is_none());
        assert!(capabilities(&v7.replace("modules=67108865\n", ""), 1234, 10001).is_none());
        assert_eq!(
            capabilities(&v6.replace("67108865", "2147483648"), 1234, 10001)
                .unwrap()
                .modules,
            Some(1 << 31)
        );
        assert!(capabilities(&v6.replace("67108865", "4294967296"), 1234, 10001).is_none());
        assert_eq!(
            capabilities(&v6, 1234, 10001).unwrap().hud,
            HudProtocol::Detailed
        );
        assert_eq!(
            capabilities(&v5, 1234, 10001).unwrap().hud,
            HudProtocol::Basic
        );
        assert!(capabilities(&v6.replace("modules=67108865\n", ""), 1234, 10001).is_none());
        assert_eq!(
            capabilities(&v4, 1234, 10001).unwrap().hud,
            HudProtocol::Unsupported
        );
        assert!(capabilities(&v5.replace("modules=67108865\n", ""), 1234, 10001).is_none());
        let paused = v3.replace("state=ready", "state=paused");
        assert!(capabilities(&paused, 1234, 10001).unwrap().paused);
        assert!(capabilities(&paused, 1234, 21001).is_none());
        assert!(!ready_status(
            &v3.replace("movement=1", "movement=4"),
            1234,
            10001
        ));
        assert!(!ready_status(&format!("{v3}movement=0\n"), 1234, 10001));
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
        hud.publish(
            123,
            Permissions {
                aim: true,
                ..Default::default()
            },
            now,
        )
        .unwrap();
        assert!(fs::read_to_string(&path)
            .unwrap()
            .contains("game_pid=123\naim=1\njump=0\n"));
        hud.publish(
            123,
            Permissions {
                jump: true,
                ..Default::default()
            },
            now,
        )
        .unwrap();
        assert!(fs::read_to_string(&path)
            .unwrap()
            .contains("game_pid=123\naim=0\njump=1\n"));
        hud.publish(
            123,
            Permissions {
                sprint: true,
                no_jump_delay: true,
                ..Default::default()
            },
            now,
        )
        .unwrap();
        let signal = fs::read_to_string(&path).unwrap();
        assert!(signal.starts_with("active=1\n"));
        assert!(signal.contains("aim=0\njump=0\nsprint=1\nno_jump_delay=1\nupdated_ms="));
        hud.publish(
            123,
            Permissions {
                modules: (1 << 30) | 1,
                ..Default::default()
            },
            now,
        )
        .unwrap();
        let modules = fs::read_to_string(&path).unwrap();
        assert!(modules.contains("aim=0\njump=0\nmodules=1073741825\nupdated_ms="));
        drop(hud);
        assert!(fs::read_to_string(&path).unwrap().starts_with("active=0\n"));
        let mut newer = HudSession {
            path: Some(path.clone()),
            last: None,
        };
        newer
            .publish(
                456,
                Permissions {
                    aim: true,
                    jump: true,
                    ..Default::default()
                },
                now,
            )
            .unwrap();
        fs::remove_file(&path).unwrap();
        newer.stop().unwrap();
        assert!(newer.last.is_none());
        newer
            .publish(
                456,
                Permissions {
                    aim: true,
                    jump: true,
                    ..Default::default()
                },
                now,
            )
            .unwrap();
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
