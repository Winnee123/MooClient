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
        let mask = modules::extension("ping_fix")
            | modules::extension("name_tags")
            | modules::extension("player_esp");
        screen.update(child.id(), mask, now);
        if !received
            && screen.status() == Some("ok")
            && screen.frame.contains("ping,0,0,0,0,76\n")
            && screen
                .frame
                .contains("player,5000,5000,500,1000,Sample,100,14|20|||||\n")
        {
            received = crate::tests::verificar_marcadores_reales(std::mem::take(&mut screen));
        }
        thread::sleep(Duration::from_millis(10));
    };
    let root = temp.canonicalize().unwrap();
    assert_eq!(dir.canonicalize().unwrap().parent(), Some(root.as_path()));
    fs::remove_dir_all(&dir).unwrap();
    assert!(exit.expect("HUD fixture JVM timed out").success());
    assert!(
        received,
        "missing status, player, latency or rendered HUD marker"
    );
}
