use super::{modules, Screen};
use std::{
    env, fs,
    process::Command,
    thread,
    time::{Duration, Instant},
};

// Build the production JAR first, then compile VisibleHudTest and HudIpcFixture
// against it into MOO_HUD_CLASSES. Both classpath entries must be absolute.
#[test]
#[ignore = "requires MOO_AGENT_JAR and MOO_HUD_CLASSES after packaging the JNI runtime"]
fn java_hud_ipc() {
    comprobar_hud(6);
    comprobar_hud(crate::BRIDGE_PROTOCOL);
}

#[test]
#[ignore = "requires a protocol 5 build and matching test fixture from the previous release"]
fn java_hud_ipc_v5() {
    comprobar_hud(5);
}

fn comprobar_hud(protocol: u32) {
    let jar = env::var_os("MOO_AGENT_JAR").expect("missing MOO_AGENT_JAR");
    let classes = env::var_os("MOO_HUD_CLASSES").expect("missing MOO_HUD_CLASSES");
    let java = env::var_os("MOO_TEST_JAVA").unwrap_or_else(|| "java".into());
    let classpath = env::join_paths([jar, classes]).unwrap();
    let temp = env::temp_dir();
    let dir = temp.join(format!(
        "moo-hud-ipc-{}-{}",
        std::process::id(),
        crate::bridge::epoch_ms()
    ));
    fs::create_dir(&dir).unwrap();
    let app_dir = dir.join("MooClient");
    fs::create_dir(&app_dir).unwrap();
    let mut session = crate::bridge::HudSession::isolated(app_dir.join("session.status"));
    fs::write(
        app_dir.join("config.json"),
        crate::config::Config::default().a_json(),
    )
    .unwrap();
    let mut child = Command::new(java)
        .current_dir(&dir)
        .env("APPDATA", &dir)
        .env("LOCALAPPDATA", &dir)
        .arg("-cp")
        .arg(classpath)
        .arg("moo.agent.HudIpcFixture")
        .spawn()
        .expect("start HUD fixture JVM");
    let mut screen = Screen::default();
    let pid = child.id();
    let text = format!("protocol={protocol}\nstate=ready\nmovement=3\nmodules=536641533\npid={pid}\nupdated_ms=10000\nworld_ticks=146\naim_applied=0\njump_applied=0\n");
    let features = crate::bridge::Report::parse(&text, pid, 10001)
        .ready
        .unwrap();
    let legacy = features.hud == crate::HudProtocol::Basic;
    modules::actualizar_puente(Some(features));
    let mut cfg = crate::config::Config::default();
    for id in ["ping_fix", "name_tags", "player_esp"] {
        assert!(
            cfg.alternar_modulo(modules::indice_por_id(id).unwrap()),
            "{id}"
        );
    }
    let mask = modules::activas(&cfg, false);
    let player = if legacy {
        "player,5000,5000,500,1000,Sample,100\n"
    } else {
        "player,5000,5000,500,1000,Sample,100,14|20|||||\n"
    };
    let mut received = false;
    let deadline = Instant::now() + Duration::from_secs(15);
    let exit = loop {
        if let Some(status) = child.try_wait().unwrap() {
            break Some(status);
        }
        let now = Instant::now();
        if now >= deadline {
            let _ = child.kill();
            child.wait().unwrap();
            break None;
        }
        if !legacy {
            session
                .publish(
                    pid,
                    crate::bridge::Permissions {
                        modules: if received { 0 } else { mask },
                        ..Default::default()
                    },
                    now,
                )
                .unwrap();
        }
        screen.update_for_protocol(child.id(), mask, now, legacy);
        if !received
            && screen.status() == Some("ok")
            && screen.frame.contains("ping,0,0,0,0,76\n")
            && screen.frame.contains(player)
        {
            received =
                crate::tests::verificar_marcadores_reales(std::mem::take(&mut screen), legacy);
        }
        thread::sleep(Duration::from_millis(10));
    };
    modules::actualizar_puente(None);
    session.stop().unwrap();
    let root = temp.canonicalize().unwrap();
    assert_eq!(dir.canonicalize().unwrap().parent(), Some(root.as_path()));
    fs::remove_dir_all(&dir).unwrap();
    assert!(exit.expect("HUD fixture JVM timed out").success());
    assert!(
        received,
        "missing status, player, latency or rendered HUD marker"
    );
}
