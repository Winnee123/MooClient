use moo_core::aim_assist::{AimAssist, Fotograma, JugadorVista, Objetivo, SalidaAim};
use moo_core::config::{Config, ModoAim};

fn config_human() -> Config {
    let mut config = Config::default();
    config.aim_modo = ModoAim::Human;
    config.aim_human.reaccion_ms = 0;
    config.aim_human.variacion_pct = 18;
    config.aim_human.fov_grados = 90;
    config.aim_human.alcance_decimas = 48;
    config.aim_human.yaw_decimas = 34;
    config.aim_human.pitch_decimas = 24;
    config
}

fn tick(
    aim: &mut AimAssist,
    config: &Config,
    now_ms: u64,
    player: &mut JugadorVista,
    target_x: f64,
) -> (f64, f64) {
    let target = [Objetivo {
        id: "bot",
        x: target_x,
        y: 0.0,
        z: 3.0,
        altura: 1.8,
        elegible: true,
        visible: true,
    }];
    let output = aim.avanzar(
        config,
        Fotograma {
            ahora_ms: now_ms,
            habilitado: true,
            jugador: *player,
            objetivos: &target,
            en_foco: true,
            menu_abierto: false,
            atacando: true,
            usando_item: false,
            minando: false,
        },
    );
    let (yaw, pitch) = match output {
        Some(SalidaAim::Camara {
            delta_yaw,
            delta_pitch,
            ..
        }) => (delta_yaw, delta_pitch),
        None => (0.0, 0.0),
        Some(SalidaAim::Servidor { .. }) => panic!("Human must adjust the camera"),
    };
    // The Lunar bridge writes float fields, so feed back the same precision.
    player.yaw = ((player.yaw as f32) + yaw as f32) as f64;
    player.pitch = ((player.pitch as f32) + pitch as f32) as f64;
    (yaw, pitch)
}

fn player() -> JugadorVista {
    JugadorVista {
        x: 0.0,
        y: 0.0,
        z: 0.0,
        altura_ojos: 1.62,
        yaw: 0.0,
        pitch: 0.0,
    }
}

#[test]
fn fixed_target_converges_without_continuous_camera_tremor() {
    let config = config_human();
    let mut aim = AimAssist::default();
    let mut player = player();
    let mut steady_motion = 0.0;
    for step in 0..100 {
        let (yaw, pitch) = tick(&mut aim, &config, step * 50, &mut player, 0.9);
        if step < 40 {
            assert!(yaw <= 0.0001, "yaw reversed direction while acquiring a fixed target");
            assert!(pitch >= -0.0001, "pitch reversed direction while acquiring a fixed target");
        }
        if step >= 40 {
            steady_motion += yaw.abs() + pitch.abs();
        }
    }
    let expected_yaw = 3.0_f64.atan2(0.9).to_degrees() - 90.0;
    let expected_pitch = -(-0.36_f64).atan2(0.9_f64.hypot(3.0)).to_degrees();
    assert!((player.yaw - expected_yaw).abs() < 0.25, "yaw must converge");
    assert!((player.pitch - expected_pitch).abs() < 0.25, "pitch must converge");
    assert!(
        steady_motion < 0.01,
        "stationary target caused {steady_motion:.3} degrees of camera motion after settling"
    );
}

#[test]
fn tiny_alternating_target_position_does_not_shake_camera() {
    let config = config_human();
    let mut aim = AimAssist::default();
    let mut player = player();
    player.pitch = -(-0.36_f64).atan2(3.0).to_degrees();
    let mut yaw_motion = 0.0;
    for step in 0..40 {
        // +/- 0.005 blocks at three blocks is about +/- 0.095 degrees.
        let x = if step % 2 == 0 { 0.005 } else { -0.005 };
        let (yaw, _) = tick(&mut aim, &config, step * 50, &mut player, x);
        yaw_motion += yaw.abs();
    }
    assert!(
        yaw_motion < 0.01,
        "subpixel target position changes caused {yaw_motion:.3} degrees of camera motion"
    );

    // A real movement remains large enough to be followed.
    for step in 40..60 {
        tick(&mut aim, &config, step * 50, &mut player, 0.5);
    }
    let expected_yaw = 3.0_f64.atan2(0.5).to_degrees() - 90.0;
    assert!(
        (player.yaw - expected_yaw).abs() < 1.0,
        "smoothing must still follow a moving target"
    );
}

#[test]
fn nearby_players_do_not_exchange_target_on_each_snapshot() {
    let config = config_human();
    let mut aim = AimAssist::default();
    let player = player();
    for step in 0..40 {
        let offset = if step % 2 == 0 { 0.015 } else { -0.015 };
        let targets = [
            Objetivo {
                id: "a",
                x: 0.1 - offset,
                y: 0.0,
                z: 3.0,
                altura: 1.8,
                elegible: true,
                visible: true,
            },
            Objetivo {
                id: "b",
                x: -0.1 - offset,
                y: 0.0,
                z: 3.0,
                altura: 1.8,
                elegible: true,
                visible: true,
            },
        ];
        let output = aim.avanzar(
            &config,
            Fotograma {
                ahora_ms: step * 50,
                habilitado: true,
                jugador: player,
                objetivos: &targets,
                en_foco: true,
                menu_abierto: false,
                atacando: true,
                usando_item: false,
                minando: false,
            },
        );
        assert!(matches!(output, Some(SalidaAim::Camara { objetivo: "a", .. })));
    }
}
