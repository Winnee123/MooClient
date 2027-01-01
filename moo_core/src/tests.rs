use super::*;
use crate::{
    hud::{caja_elemento_hud, ElementoHud},
    imgui_renderer::ImguiRenderer,
    modules::{indice_por_id, Categoria, Motor},
    panel::{layout_hud_pagina, layout_modulos_pagina, layout_panel, PASO_MODULO},
};

// Dear ImGui solo admite un contexto activo por proceso. La prueba de
// arranque también lo crea, aunque lo haga en otro hilo.
static IMGUI: std::sync::Mutex<()> = std::sync::Mutex::new(());

fn prueba(nombre: &str) -> App {
    let dir = std::env::temp_dir().join(format!("moo-prueba-{}-{nombre}", std::process::id()));
    let mut st = Estado::nuevo();
    st.visible = true;
    st.menu_abierto = true;
    st.geometria = (0, 0, 854, 480);
    App {
        st,
        session: bridge::HudSession::default(),
        scene: visible::Screen::default(),
        salud_visual: visuales::Monitor::default(),
        game_pid: None,
        conoce_estado_juego: false,
        dir,
        perfiles: Vec::new(),
        perfil: 0,
        aviso: None,
        clics: Pulsaciones::default(),
        auto_clicker: AutoClicker::default(),
        diagnostico_auto_clicker: DiagnosticoAutoClicker::default(),
    }
}

#[test]
fn reiniciar_lunar_con_el_hud_abierto_desactiva_ambos_modulos() {
    let mut app = prueba("restart");
    let features = Some(bridge::Features {
        silent: true,
        sprint: true,
        no_jump_delay: true,
        paused: false,
        modules: None,
        hud: HudProtocol::Unsupported,
    });
    app.actualizar_partida(123, features);
    let aim = indice_por_id("aim_assist").unwrap();
    let jump = indice_por_id("jump_reset").unwrap();
    assert!(app.st.config.alternar_modulo(aim));
    assert!(app.st.config.alternar_modulo(jump));
    app.st.config.jump_reset_chance_pct = 37;
    for id in ["sprint", "no_jump_delay", "auto_clicker"] {
        assert!(app.st.config.alternar_modulo(indice_por_id(id).unwrap()));
    }
    app.actualizar_partida(123, None);
    assert!(!app.st.config.activo("aim_assist"));
    app.actualizar_partida(123, features);
    assert!(app.st.config.activo("aim_assist"));
    assert!(app.st.config.activo("jump_reset"));
    assert!(app.actualizar_partida(456, features));
    for id in MODULOS_DE_SESION {
        assert!(!app.st.config.activo(id));
    }
    assert!(!app.st.config.activo("aim_assist"));
    assert!(!app.st.config.activo("jump_reset"));
    assert_eq!(app.st.config.jump_reset_chance_pct, 37);
    modules::actualizar_puente(None);
}

#[test]
fn los_menus_y_la_salida_del_mundo_suspenden_los_clics() {
    let mut app = prueba("sin-entrada");
    let mut estado = bridge::Features::default();
    app.actualizar_partida(123, Some(estado));
    assert!(!app.entrada_suspendida(Some(estado)));
    estado.paused = true;
    app.actualizar_partida(123, Some(estado));
    assert!(app.entrada_suspendida(Some(estado)));
    app.actualizar_partida(123, None);
    assert!(app.entrada_suspendida(None));
    app.actualizar_partida(456, None);
    assert!(!app.entrada_suspendida(None));
}

#[test]
fn una_lectura_breve_no_interrumpe_la_sesion_al_publicar() {
    let dir = prueba("writer").dir;
    let path = dir.join("session.status");
    escribir_archivo(&path, "anterior").unwrap();
    let lector = fs::OpenOptions::new()
        .read(true)
        .share_mode(1)
        .open(&path)
        .unwrap();
    let (tx, rx) = std::sync::mpsc::channel();
    let liberar = thread::spawn(move || {
        tx.send(()).unwrap();
        thread::sleep(Duration::from_millis(3));
        drop(lector);
    });
    rx.recv().unwrap();
    escribir_archivo(&path, "nuevo").unwrap();
    liberar.join().unwrap();
    assert_eq!(fs::read_to_string(&path).unwrap(), "nuevo");
    fs::remove_file(path).unwrap();
    fs::remove_dir(dir).unwrap();
}

#[test]
fn no_abre_dos_ventanas_que_puedan_enviar_clics() {
    let dir = prueba("lock").dir;
    let primero = reservar_hud(&dir).unwrap();
    assert_eq!(
        reservar_hud(&dir).unwrap_err().kind(),
        io::ErrorKind::AlreadyExists
    );
    drop(primero);
    drop(reservar_hud(&dir).unwrap());
    fs::remove_file(dir.join("hud.lock")).unwrap();
    fs::remove_dir(dir).unwrap();
}

#[test]
fn guardar_hud_no_deja_ordenes_activas_para_el_agente_anterior() {
    let mut app = prueba("session-settings");
    let ruta = app.dir.join("config.json");
    escribir_archivo(&ruta, r#"{"mod_aim_assist":true,"mod_jump_reset":true,"mod_auto_clicker":true,"mod_sprint":true,"mod_no_jump_delay":true,"mod_fullbright":true,"mod_auto_pot":true,"other":42}"#).unwrap();
    desarmar_config_anterior(&ruta).unwrap();
    let migrated: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(&ruta).unwrap()).unwrap();
    assert_eq!(migrated["other"], 42);
    assert_eq!(migrated["mod_aim_assist"], false);
    assert_eq!(migrated["mod_jump_reset"], false);
    for id in MODULOS_DE_SESION {
        assert_eq!(migrated[format!("mod_{id}")], false);
        app.st.config.modulos[indice_por_id(id).unwrap()] = true;
    }
    for id in ["fullbright", "auto_pot"] {
        assert_eq!(migrated[format!("mod_{id}")], false);
    }
    for &id in modules::EXTENSIONES {
        app.st.config.modulos[indice_por_id(id).unwrap()] = true;
    }
    app.st.config.aim_human.fov_grados = 31;
    app.guardar();
    let saved = Config::parsear(&fs::read_to_string(&ruta).unwrap());
    for id in MODULOS_DE_SESION
        .into_iter()
        .chain(modules::EXTENSIONES.iter().copied())
    {
        assert!(!saved.modulos[indice_por_id(id).unwrap()]);
        assert!(app.st.config.modulos[indice_por_id(id).unwrap()]);
    }
    assert_eq!(saved.aim_human.fov_grados, 31);
    fs::remove_file(ruta).unwrap();
    fs::remove_dir(app.dir).unwrap();
}

#[test]
fn editor_mueve_y_guarda_los_cinco_elementos() {
    let mut app = prueba("editor");
    for id in ["debug", "notifications"] {
        app.st.config.alternar_modulo(indice_por_id(id).unwrap());
    }
    let hp = layout_hud_pagina(&layout_panel(854, 480), 0);
    app.clic(hp.editar.l + 3, hp.editar.t + 4);
    for elemento in ElementoHud::TODOS {
        let caja = caja_elemento_hud(elemento, 854, 480, &app.st.config);
        app.clic(caja.l + 6, caja.t + 7);
        assert_eq!(app.st.arrastre.map(|a| a.elemento), Some(elemento));
        let y = 40 + elemento.indice() as i32 * 52;
        app.mover(366, y + 7);
        app.soltar();
        assert_eq!(
            app.st.config.pos_hud(elemento.indice()),
            config::Posicion { x: 360, y }
        );
    }
    app.alternar(true);
    assert!(app.st.menu_abierto && !app.st.editando_hud);
    app.ocultar();
    let ruta = app.dir.join("config.json");
    assert_eq!(
        Config::parsear(&fs::read_to_string(&ruta).unwrap()),
        app.st.config
    );
    fs::remove_file(ruta).unwrap();
    fs::remove_dir(app.dir).unwrap();
}

#[test]
fn el_panel_no_presenta_pendientes_como_funcionales() {
    let mut app = prueba("catalogo");
    let lp = layout_panel(854, 480);
    for cat in Categoria::TODAS.into_iter().skip(1) {
        let mp = layout_modulos_pagina(&lp, cat, 0, None, &app.st.config, app.st.ritmo);
        let mut vistos = std::collections::HashSet::new();
        let posiciones = (0..=mp.max_scroll)
            .step_by(PASO_MODULO as usize)
            .chain(std::iter::once(mp.max_scroll));
        for scroll in posiciones {
            let pagina =
                layout_modulos_pagina(&lp, cat, scroll, None, &app.st.config, app.st.ritmo);
            for fila in pagina.filas {
                let m = MODULOS[fila.indice];
                if m.motor() == Motor::Local {
                    continue;
                }
                let x = fila.caja.l + 5;
                let y = (fila.caja.t + 5).max(pagina.area_lista.t + 1);
                if !fila.caja.contiene(x, y) || y >= pagina.area_lista.b {
                    continue;
                }
                vistos.insert(fila.indice);
                app.st.pestana = cat;
                app.st.scroll = scroll;
                app.st.modulo_seleccionado = None;
                app.st.config.modulos[fila.indice] = true;
                app.clic(x, y);
                assert_eq!(app.st.modulo_seleccionado, None);
                app.clic_derecho(x, y);
                assert_eq!(app.st.modulo_seleccionado, Some(fila.indice));
                assert!(!app.st.config.modulo_activo(fila.indice));
                assert!(app.st.config.modulos[fila.indice]);
                assert!(!m.disponible());
            }
        }
        let pendientes = MODULOS
            .iter()
            .filter(|m| m.categoria == cat && m.motor() != Motor::Local)
            .count();
        assert_eq!(vistos.len(), pendientes, "{cat:?}");
    }
    assert!(!app.dir.exists());
}

#[test]
fn el_contador_cps_cuenta_flancos_y_descarta_clics_viejos() {
    let t = Instant::now();
    let mut p = Pulsaciones::default();
    assert!(p.contar(t, 0, 32));
    assert!(!p.contar(t, 32, 32));
    assert!(p.contar(t + Duration::from_millis(100), 32, 96));
    assert_eq!(p.botones.each_ref().map(VecDeque::len), [1, 1]);
    assert!(p.contar(t + Duration::from_millis(1000), 0, 0));
    assert_eq!(p.botones.each_ref().map(VecDeque::len), [0, 1]);
}

#[test]
fn boton_importar_usa_el_perfil_elegido_y_el_overlay_es_arraylist() {
    let mut app = prueba("perfil");
    app.st.pestana = Categoria::Utility;
    fs::create_dir_all(&app.dir).unwrap();
    let ruta = app.dir.join("perfil");
    let perfil = r#"{"Mod Overlay":{},"Auto Clicker":{"target_cps":16},"Sprint":{"__on":true}}"#;
    fs::write(&ruta, perfil).unwrap();
    app.perfiles.push(app.dir.join("otro"));
    app.perfiles.push(ruta.clone());
    let mp = layout_modulos_pagina(
        &layout_panel(854, 480),
        Categoria::Utility,
        0,
        app.st.modulo_seleccionado,
        &app.st.config,
        app.st.ritmo,
    );
    app.clic(mp.perfil.l + 4, mp.perfil.t + 4);
    app.clic(mp.importar.l + 4, mp.importar.t + 4);
    assert_eq!(app.st.config.auto_clicker_cps, 16);
    assert!(!app.st.config.arraylist);
    assert!(!app.st.config.activo("sprint"));
    assert!(!app.st.config.modulos[indice_por_id("sprint").unwrap()]);
    app.st
        .config
        .alternar_modulo(indice_por_id("mod_overlay").unwrap());
    assert!(app.st.config.arraylist);
    assert_eq!(fs::read_to_string(&ruta).unwrap(), perfil);
    fs::remove_file(ruta).unwrap();
    fs::remove_file(app.dir.join("config.json")).unwrap();
    fs::remove_dir(app.dir).unwrap();
}

#[test]
fn player_esp_muestra_interruptor_y_se_activa_con_los_tres_puentes() {
    let mut app = prueba("bridge-v5-v6-v7");
    let panel = layout_panel(854, 480);
    let tab = Categoria::Visual;
    app.st.pestana = tab;
    let id = indice_por_id("player_esp").unwrap();
    let marker = modules::extension("player_esp");
    let mut comprobar = |version: u32,
                         estado: &str,
                         mask: u32,
                         ahora: u64,
                         esperado: Option<&str>| {
        let text = format!("protocol={version}\nstate={estado}\nmovement=3\nmodules={mask}\npid=9660\nupdated_ms=10000\nworld_ticks=146\naim_applied=0\njump_applied=0\n");
        let report = bridge::Report::parse(&text, 9660, ahora);
        app.actualizar_partida(9660, report.ready);
        modules::motivo_puente(report.reason);
        app.st.config.modulos[id] = false;
        let panel_mod = layout_modulos_pagina(&panel, tab, 0, None, &app.st.config, false);
        let fila = panel_mod
            .filas
            .iter()
            .find(|fila| fila.indice == id)
            .unwrap();
        let zona = grafico::caja_interruptor(fila.caja);
        let (x, y) = ((zona.l + zona.r) / 2, (zona.t + zona.b) / 2);
        let hit = panel::hit_test_menu(854, 480, tab, 0, None, &app.st.config, false, x, y);
        if let Some(reason) = esperado {
            assert_eq!(MODULOS[id].estado_puente(), reason);
            assert_eq!(hit, Some(Hover::Modulo(id)));
            assert!(!app.st.config.alternar_modulo(id));
            assert_eq!(modules::activas(&app.st.config, false), 0);
        } else {
            assert_eq!(hit, Some(Hover::InterruptorModulo(id)));
            assert!(clic_abajo(&mut app.st, 854, 480, x, y).guardar);
            assert!(app.st.config.activo("player_esp"));
            assert_eq!(modules::activas(&app.st.config, false), marker);
            assert_eq!(modules::activas(&app.st.config, true), 0);
            assert_eq!(modules::hud_basico(), version == 5);
            assert_eq!(modules::preferencias_anteriores("safe_walk"), version < 7);
            assert!(!modules::preferencias_anteriores("player_esp"));
        }
    };
    let mask = 536641533;
    for v in [5, 6, 7] {
        comprobar(v, "waiting_world", mask, 10050, Some("join world"));
        comprobar(v, "ready", mask, 10100, None);
        comprobar(v, "paused", mask, 10100, None);
        comprobar(v, "ready", mask & !marker, 10100, Some("unavailable"));
        comprobar(v, "error_tick", mask, 10100, Some("bridge error"));
        comprobar(v, "stopped", mask, 10100, Some("stopped"));
        comprobar(v, "ready", mask, 20001, Some("stale"));
    }
    comprobar(4, "ready", mask, 10100, Some("update"));
    modules::actualizar_puente(None);
    modules::motivo_puente(None);
}

#[test]
fn permisos_de_extension_dependen_del_juego_y_la_pantalla() {
    let mut app = prueba("capabilities");
    let all = Some(bridge::Features {
        modules: Some(u32::MAX),
        hud: HudProtocol::WithPreferences,
        ..Default::default()
    });
    app.actualizar_partida(101, all);
    for (i, &id) in modules::EXTENSIONES.iter().enumerate() {
        let index = indice_por_id(id).unwrap();
        assert!(app.st.config.alternar_modulo(index), "{id}");
        assert_eq!(
            modules::activas(&app.st.config, false),
            ((1_u64 << (i + 1)) - 1) as u32
        );
    }
    assert_eq!(modules::activas(&app.st.config, true), 0xf << 15);
    app.actualizar_partida(101, Some(bridge::Features::default()));
    assert_eq!(modules::activas(&app.st.config, false), 0);
    app.actualizar_partida(101, all);
    for id in [
        "refill",
        "inv_manager",
        "auto_pot",
        "auto_soup",
        "chest_stealer",
        "timer",
    ] {
        assert!(!app.st.config.activo(id));
    }
    assert!(app.st.config.activo("fullbright"));
    app.actualizar_partida(102, all);
    assert_eq!(modules::activas(&app.st.config, false), 0);
    modules::actualizar_puente(None);
}

#[test]
fn preferencias_por_modulo_sobreviven_y_se_restablecen_sin_tocar_los_demas() {
    let mut app = prueba("per-module");
    let id = "auto_clicker";
    let i = indice_por_id(id).unwrap();
    let n = indice_por_id("notifications").unwrap();
    app.st.config.modulos[n] = true;
    app.st.config.modulos[i] = true;
    app.st.config.auto_clicker_cps = 16;
    app.st.config.jump_reset_chance_pct = 61;
    app.st.pestana = Categoria::Combat;
    app.st.modulo_seleccionado = Some(i);
    let lp = layout_panel(854, 480);
    let detalle = layout_modulos_pagina(&lp, app.st.pestana, 0, Some(i), &app.st.config, false);
    let click = |st: &mut Estado, num: usize| {
        let caja = detalle.preferencias[num];
        assert!(clic_abajo(st, 854, 480, caja.l + 3, caja.b - 4).guardar);
    };
    for n in 0..3 {
        click(&mut app.st, n);
    }
    let cfg = Config::parsear(&app.st.config.a_json());
    assert_eq!(cfg, app.st.config);
    assert!(cfg.visuales.sin_lista.contains(id));
    assert_eq!(
        layout_modulos_pagina(&lp, app.st.pestana, 0, None, &cfg, false).filas[0].indice,
        i
    );
    app.avisar_cambio_modulo(i);
    assert!(app.aviso.is_none());
    click(&mut app.st, 3);
    app.avisar_cambio_modulo(i);
    assert!(app.aviso.is_some());
    assert!(app.st.config.modulo_activo(i));
    assert!(app.st.config.visuales.fijados.contains(id));
    assert!(!app.st.config.visuales.sin_lista.contains(id));
    assert_eq!(
        app.st.config.auto_clicker_cps,
        Config::default().auto_clicker_cps
    );
    assert_eq!(app.st.config.jump_reset_chance_pct, 61);
}

#[test]
fn avisos_de_teclado_y_menu_respetan_notifications() {
    let mut app = prueba("notifications");
    let i = indice_por_id("auto_clicker").unwrap();
    let n = indice_por_id("notifications").unwrap();
    app.st.config.modulos[n] = true;
    for state in [true, false] {
        app.st.config.modulos[i] = state;
        app.avisar_cambio_modulo(i);
        assert!(app
            .aviso
            .take()
            .unwrap()
            .0
            .ends_with(if state { "enabled" } else { "disabled" }));
    }
    app.st.config.modulos[n] = false;
    app.avisar_cambio_modulo(i);
    assert!(app.aviso.is_none());
}

#[test]
fn las_69_filas_respetan_las_capacidades_de_la_partida() {
    let mut app = prueba("runtime-ui");
    let features = bridge::Features {
        silent: true,
        sprint: true,
        no_jump_delay: true,
        paused: false,
        modules: Some(u32::MAX & !2),
        hud: HudProtocol::WithPreferences,
    };
    let _guard = IMGUI.lock().unwrap_or_else(|e| e.into_inner());
    let mut imgui = ImguiRenderer::new().unwrap();
    for loaded in [true, false] {
        modules::actualizar_puente(loaded.then_some(features));
        for (w, h) in [(320, 320), (854, 480), (1280, 720)] {
            let mut checked = std::collections::HashSet::new();
            let panel = layout_panel(w, h);
            for tab in Categoria::TODAS
                .into_iter()
                .filter(|t| *t != Categoria::Hud)
            {
                let page = |offset| {
                    layout_modulos_pagina(&panel, tab, offset, None, &app.st.config, false)
                };
                let max = page(0).max_scroll;
                for offset in (0..=max)
                    .step_by(PASO_MODULO as usize)
                    .chain(std::iter::once(max))
                {
                    let menu = page(offset);
                    for row in &menu.filas {
                        let i = row.indice;
                        let toggle = grafico::caja_interruptor(row.caja);
                        let (x, y) = ((toggle.l + toggle.r) / 2, (toggle.t + toggle.b) / 2);
                        if !menu.area_lista.contiene(x, y) {
                            continue;
                        }
                        let hit = panel::hit_test_menu(
                            w,
                            h,
                            tab,
                            offset,
                            None,
                            &app.st.config,
                            false,
                            x,
                            y,
                        );
                        let expected =
                            if MODULOS[i].id != "gui" && app.st.config.modulo_disponible(i) {
                                Hover::InterruptorModulo(i)
                            } else {
                                Hover::Modulo(i)
                            };
                        assert_eq!(hit, Some(expected), "{} at {w}x{h}", MODULOS[i].id);
                        checked.insert(i);
                    }
                }
            }
            assert_eq!(checked.len(), MODULOS.len());
        }
        if let Some(dir) = std::env::var_os("MOO_GUI_PREVIEW").map(PathBuf::from) {
            fs::create_dir_all(&dir).unwrap();
            app.st.pestana = Categoria::Visual;
            let image = render_gui(&app, &mut imgui);
            guardar_bmp_gui(
                &dir.join(format!("visuals-ready-{loaded}.bmp")),
                &image,
                854,
                480,
            );
        }
    }
}

#[test]
fn clic_derecho_visual_permite_cambiar_y_guardar_cada_control() {
    let mut app = prueba("visual-settings");
    let _guard = IMGUI.lock().unwrap_or_else(|e| e.into_inner());
    let mut imgui = ImguiRenderer::new().unwrap();
    modules::actualizar_puente(Some(bridge::Features {
        modules: Some(u32::MAX & !2),
        hud: HudProtocol::WithPreferences,
        silent: true,
        ..Default::default()
    }));
    for (w, h) in [(320, 320), (854, 480), (1280, 720)] {
        app.st.geometria = (0, 0, w, h);
        let lp = layout_panel(w, h);
        for &(id, ops) in visuales::ESQUEMAS {
            let i = indice_por_id(id).unwrap();
            app.st.config = Config::default();
            let tab = MODULOS[i].categoria;
            app.st.pestana = tab;
            app.st.modulo_seleccionado = None;
            let max = layout_modulos_pagina(&lp, tab, 0, None, &app.st.config, false).max_scroll;
            let (offset, x, y) = (0..=max)
                .step_by(PASO_MODULO as usize)
                .chain(std::iter::once(max))
                .find_map(|offset| {
                    let mp = layout_modulos_pagina(&lp, tab, offset, None, &app.st.config, false);
                    mp.filas
                        .iter()
                        .find(|r| {
                            r.indice == i && mp.area_lista.contiene(r.caja.l + 12, r.caja.t + 20)
                        })
                        .map(|r| (offset, r.caja.l + 12, r.caja.t + 20))
                })
                .expect("visible module row");
            app.st.scroll = offset;
            let activo = app.st.config.modulo_activo(i);
            assert!(app.clic_derecho(x, y), "{w} {id}");
            assert_eq!(app.st.modulo_seleccionado, Some(i));
            assert_eq!(app.st.config.modulo_activo(i), activo);
            let base = layout_modulos_pagina(&lp, tab, 0, Some(i), &app.st.config, false);
            assert_eq!(base.visuales.len(), ops.len());
            if let Some(dir) = std::env::var_os("MOO_GUI_PREVIEW").map(PathBuf::from) {
                fs::create_dir_all(&dir).unwrap();
                if w == 854 || id == "name_tags" || id == "item_esp" {
                    let pixels = render_gui(&app, &mut imgui);
                    guardar_bmp_gui(&dir.join(format!("settings-{id}-{w}.bmp")), &pixels, w, h);
                    if w == 854 && matches!(id, "name_tags" | "player_esp" | "gui") {
                        let original = app.st.config.clone();
                        app.st.config = Config::parsear(
                            r#"{
                            "visual_player_esp_name":1, "visual_player_esp_fill":18,
                            "visual_player_esp_style":1, "visual_player_esp_health":1,
                            "visual_name_tags_health":1, "visual_name_tags_equipment":1,
                            "visual_name_tags_effects":1, "visual_name_tags_display":1,
                            "visual_gui_mouse_style":1, "visual_gui_key_style":1
                        }"#,
                        );
                        let customized = render_gui(&app, &mut imgui);
                        assert!(pixels != customized, "{id}");
                        guardar_bmp_gui(&dir.join(format!("example-{id}.bmp")), &customized, w, h);
                        app.st.config = original;
                    }
                }
            }
            for (n, &op) in ops.iter().enumerate() {
                app.st.scroll =
                    ((base.visuales[n].t - base.area_lista.t).max(0) as usize).min(base.max_scroll);
                let mp =
                    layout_modulos_pagina(&lp, tab, app.st.scroll, Some(i), &app.st.config, false);
                let fila = mp.visuales[n];
                let (lo, hi) = op.limites();
                let target = if op.inicial == lo { hi } else { lo };
                let c = op.zona(fila);
                let y = (c.t + c.b) / 2;
                let x = match op.tipo {
                    visuales::Control::Barra(..) => c.l,
                    _ => {
                        let z = op.segmento(fila, target);
                        (z.l + z.r) / 2
                    }
                };
                assert!(mp.area_lista.contiene(x, y), "{id} {} at {w}", op.clave);
                app.clic(x, y);
                if matches!(op.tipo, visuales::Control::Texto(..)) {
                    let edicion = app.st.edicion.as_mut().expect("clicked text field");
                    edicion.escribir('\u{1}');
                    for letra in "Alex, 260, día".chars() {
                        edicion.escribir(letra);
                    }
                    if w == 854 {
                        let pixels = render_gui(&app, &mut imgui);
                        if let Some(dir) = std::env::var_os("MOO_GUI_PREVIEW").map(PathBuf::from) {
                            guardar_bmp_gui(
                                &dir.join(format!("editing-{id}-{}.bmp", op.clave)),
                                &pixels,
                                w,
                                h,
                            );
                        }
                    }
                    app.confirmar_edicion();
                    let json = fs::read_to_string(app.dir.join("config.json")).unwrap();
                    assert_eq!(
                        Config::parsear(&json).visuales.texto(id, op.clave),
                        "Alex, 260, día"
                    );
                    continue;
                }
                if matches!(op.tipo, visuales::Control::Barra(..)) {
                    assert!(app.st.slider.is_some(), "{id} {}", op.clave);
                    app.mover(if target == hi { c.r } else { c.l }, y);
                    app.soltar();
                }
                let json = fs::read_to_string(app.dir.join("config.json")).unwrap();
                assert_eq!(
                    op.valor(id, &Config::parsear(&json)),
                    target,
                    "{w} {id} {}",
                    op.clave
                );
                assert_eq!(app.st.config.modulo_activo(i), activo);
                if matches!(op.tipo, visuales::Control::Color) {
                    let z = op.segmento(fila, crate::config::PALETA.len() as u32);
                    app.clic((z.l + z.r) / 2, y);
                    let campo = app.st.edicion.as_mut().unwrap();
                    for c in "08bAdD".chars() {
                        campo.escribir(c);
                    }
                    app.confirmar_edicion();
                    let json = fs::read_to_string(app.dir.join("config.json")).unwrap();
                    let ajustes = Config::parsear(&json).visuales;
                    assert_eq!(ajustes.color_for(id, op.clave, 0), rgb(8, 186, 221));
                }
            }
            assert!(app.clic_derecho(base.volver.l + 3, base.volver.t + 4));
            assert_eq!(app.st.scroll, offset);
            if id == "gui" {
                app.clic(x, y);
                assert_eq!(app.st.pestana, Categoria::Hud);
            }
        }
    }
    modules::actualizar_puente(None);
    fs::remove_file(app.dir.join("config.json")).unwrap();
    fs::remove_dir(app.dir).unwrap();
}

#[test]
fn compatibilidad_del_catalogo_y_controles() {
    let mut totales = [0; 3];
    for m in &MODULOS {
        totales[m.motor() as usize] += 1;
        if m.motor() != Motor::Pendiente {
            assert!(
                !m.nombre.is_empty() && !m.descripcion.is_empty(),
                "{}",
                m.id
            );
        }
    }
    assert_eq!(
        totales,
        [
            5,
            MODULOS.len() - 9 - modules::EXTENSIONES.len(),
            4 + modules::EXTENSIONES.len()
        ]
    );
    for (w, h) in [(320, 320), (410, 390), (640, 430), (854, 480), (1280, 720)] {
        let lp = layout_panel(w, h);
        let mp = layout_modulos_pagina(
            &lp,
            Categoria::Utility,
            usize::MAX,
            None,
            &Config::default(),
            false,
        );
        assert!(mp.filas.last().unwrap().caja.b <= mp.perfil.t);
        assert!(mp.importar.b <= lp.contenido.b);
        assert_eq!(
            panel::hit_test_menu(
                w,
                h,
                Categoria::Utility,
                0,
                None,
                &Config::default(),
                false,
                mp.importar.l + 2,
                mp.importar.t + 2
            ),
            Some(Hover::Importar)
        );
    }
}

#[test]
fn el_hilo_del_hud_arranca_y_termina_sin_abrir_el_juego() {
    let _guard = IMGUI.lock().unwrap_or_else(|e| e.into_inner());
    let mut control = Control::iniciar(|_| false).unwrap();
    std::thread::sleep(Duration::from_millis(130));
    assert!(control.resultado().is_none());
    control.fin.store(true, Ordering::Release);
    control.hilo.take().unwrap().join().unwrap().unwrap();
}

#[test]
fn el_panel_y_el_editor_se_dibujan_en_memoria() {
    use std::ptr::null_mut;
    use windows_sys::Win32::Graphics::Gdi::*;
    let mut app = prueba("render");
    let (w, h) = (854, 480);
    app.perfiles.push(PathBuf::from("Principal"));
    for id in ["notifications", "debug"] {
        app.st.config.alternar_modulo(indice_por_id(id).unwrap());
    }
    let mut info = BITMAPINFO::default();
    info.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
    info.bmiHeader.biWidth = w;
    info.bmiHeader.biHeight = h;
    info.bmiHeader.biPlanes = 1;
    info.bmiHeader.biBitCount = 32;
    unsafe {
        let dc = CreateCompatibleDC(null_mut());
        assert!(!dc.is_null());
        let mut bits = null_mut();
        let bitmap = CreateDIBSection(dc, &info, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
        assert!(!bitmap.is_null());
        let anterior = SelectObject(dc, bitmap);
        for (name, tab, editor) in [
            ("hud", Categoria::Hud, false),
            ("otros", Categoria::Utility, false),
            ("editor", Categoria::Hud, true),
            ("combat", Categoria::Combat, false),
        ] {
            app.st.pestana = tab;
            app.st.editando_hud = editor;
            app.pintar(dc, w, h);
            GdiFlush();
            let px = std::slice::from_raw_parts(bits as *const u8, (w * h * 4) as usize);
            assert!(px.chunks_exact(4).filter(|p| p[1] > 130).count() > 180);
            if let Some(dir) = std::env::var_os("MOO_CAPTURAS") {
                let mut bmp = Vec::from(*b"BM");
                for value in [
                    54 + px.len() as u32,
                    0,
                    54,
                    40,
                    w as u32,
                    h as u32,
                    0x0020_0001,
                    0,
                    px.len() as u32,
                    0,
                    0,
                    0,
                    0,
                ] {
                    bmp.extend(value.to_le_bytes());
                }
                bmp.extend_from_slice(px);
                fs::write(PathBuf::from(dir).join(format!("{name}.bmp")), bmp).unwrap();
            }
        }
        SelectObject(dc, anterior);
        DeleteObject(bitmap);
        DeleteDC(dc);
    }
}

/// Exporta el mismo DIB que presenta la ventana: GDI primero y el renderer
/// ImGui sobre esos píxeles. Se ejecuta manualmente con MOO_GUI_PREVIEW=directorio.
#[test]
#[ignore = "Exporta capturas de la GUI sin abrir Minecraft"]
fn exportar_gui_completa() {
    let Some(destino) = std::env::var_os("MOO_GUI_PREVIEW").map(PathBuf::from) else {
        return;
    };
    fs::create_dir_all(&destino).unwrap();
    let mut app = prueba("gui-preview");
    let auto = indice_por_id("auto_clicker").unwrap();
    let aim = indice_por_id("aim_assist").unwrap();
    let jump = indice_por_id("jump_reset").unwrap();
    app.st.config.jump_reset_chance_pct = 75;
    app.st.config.jump_reset_accuracy_min_pct = 40;
    app.st.config.jump_reset_accuracy_max_pct = 65;
    app.st.config.auto_clicker_cps_modo = config::CpsAutoClicker::Range;
    app.st.config.auto_clicker_min_cps = 14;
    app.st.config.auto_clicker_max_cps = 18;
    app.st.config.alternar_modulo(auto);
    let _guard = IMGUI.lock().unwrap_or_else(|e| e.into_inner());
    let mut imgui = ImguiRenderer::new().unwrap();
    let casos = [
        ("hud-1280", 1280, 720, Categoria::Hud, None, 0, false),
        (
            "combat-list-1280",
            1280,
            720,
            Categoria::Combat,
            None,
            0,
            false,
        ),
        (
            "auto-1280",
            1280,
            720,
            Categoria::Combat,
            Some(auto),
            0,
            false,
        ),
        (
            "auto-854",
            854,
            480,
            Categoria::Combat,
            Some(auto),
            0,
            false,
        ),
        (
            "auto-320-top",
            320,
            320,
            Categoria::Combat,
            Some(auto),
            0,
            false,
        ),
        (
            "auto-320-bottom",
            320,
            320,
            Categoria::Combat,
            Some(auto),
            usize::MAX,
            false,
        ),
        (
            "aim-1280",
            1280,
            720,
            Categoria::Combat,
            Some(aim),
            0,
            false,
        ),
        (
            "jump-1280",
            1280,
            720,
            Categoria::Move,
            Some(jump),
            0,
            false,
        ),
        ("jump-854", 854, 480, Categoria::Move, Some(jump), 0, false),
        (
            "jump-320",
            320,
            320,
            Categoria::Move,
            Some(jump),
            usize::MAX,
            false,
        ),
        ("visuals-1280", 1280, 720, Categoria::Visual, None, 0, false),
        (
            "rhythm-1280",
            1280,
            720,
            Categoria::Combat,
            Some(auto),
            0,
            true,
        ),
    ];
    for (nombre, w, h, pestana, seleccionado, scroll, ritmo) in casos {
        app.st.geometria = (0, 0, w, h);
        app.st.pestana = pestana;
        app.st.modulo_seleccionado = seleccionado;
        app.st.ritmo = ritmo;
        let mp = layout_modulos_pagina(
            &layout_panel(w, h),
            pestana,
            0,
            seleccionado,
            &app.st.config,
            ritmo,
        );
        app.st.scroll = scroll.min(mp.max_scroll);
        let pixels = render_gui(&app, &mut imgui);
        guardar_bmp_gui(&destino.join(format!("{nombre}.bmp")), &pixels, w, h);
    }
}

#[test]
fn el_aro_coincide_con_las_barras_de_cps_fijo_y_fov() {
    use cow::Aro;
    let mut app = prueba("aro-fijo");
    let (_, _, w, h) = app.st.geometria;
    app.st.pestana = Categoria::Combat;
    app.st.config.auto_clicker_cps_modo = config::CpsAutoClicker::Fixed;
    for id in ["auto_clicker", "aim_assist"] {
        let i = indice_por_id(id).unwrap();
        app.st.modulo_seleccionado = Some(i);
        let mp = layout_modulos_pagina(
            &layout_panel(w, h),
            app.st.pestana,
            0,
            Some(i),
            &app.st.config,
            false,
        );
        let barra = if id == "auto_clicker" {
            mp.cps
        } else {
            mp.aim_sliders[0]
        };
        let y = (barra.t + barra.b) / 2;
        app.clic(barra.l, y);
        assert_eq!(
            pintar_panel::aro_resumen(i, &app.st.config),
            Aro::Valor(0.0)
        );
        app.mover(barra.r, y);
        assert_eq!(
            pintar_panel::aro_resumen(i, &app.st.config),
            Aro::Valor(1.0)
        );
        assert!(soltar(&mut app.st));
    }
}

#[test]
fn el_aro_se_mueve_al_arrastrar_cada_extremo_del_rango() {
    use config::{CpsAutoClicker, CPS_MAXIMO, CPS_MINIMO};
    let _guard = IMGUI.lock().unwrap_or_else(|e| e.into_inner());
    let mut imgui = ImguiRenderer::new().unwrap();
    let mut app = prueba("aro");
    let (_, _, w, h) = app.st.geometria;
    let auto = indice_por_id("auto_clicker").unwrap();
    app.st.pestana = Categoria::Combat;
    app.st.modulo_seleccionado = Some(auto);
    app.st.config.auto_clicker_cps_modo = CpsAutoClicker::Range;
    app.st.config.auto_clicker_min_cps = 14;
    app.st.config.auto_clicker_max_cps = 18;
    app.st.config.alternar_modulo(auto);
    let mp = layout_modulos_pagina(
        &layout_panel(w, h),
        app.st.pestana,
        0,
        Some(auto),
        &app.st.config,
        false,
    );
    let arrastrar =
        |app: &mut App, pista: Caja, desde: u32, hasta: u32, imgui: &mut ImguiRenderer| {
            let x = |v| {
                pista.l
                    + ((v - CPS_MINIMO) * pista.ancho() as u32 / (CPS_MAXIMO - CPS_MINIMO)) as i32
            };
            let y = (pista.t + pista.b) / 2;
            app.clic(x(desde), y);
            if let Some(dir) = std::env::var_os("MOO_GUI_PREVIEW").map(PathBuf::from) {
                for paso in 1..desde.abs_diff(hasta) {
                    let valor = if hasta > desde {
                        desde + paso
                    } else {
                        desde - paso
                    };
                    app.mover(x(valor), y);
                    let pixels = render_gui(app, imgui);
                    guardar_bmp_gui(&dir.join(format!("aro-{desde}-{paso}.bmp")), &pixels, w, h);
                }
            }
            app.mover(x(hasta), y);
            // Soltar en memoria, sin escribir la configuración del usuario.
            assert!(soltar(&mut app.st));
        };
    let capturar = |app: &App, nombre: &str, esperado, imgui: &mut ImguiRenderer| {
        let cfg = &app.st.config;
        assert_eq!(
            (cfg.auto_clicker_min_cps, cfg.auto_clicker_max_cps),
            esperado
        );
        let pixels = render_gui(app, imgui);
        if let Some(dir) = std::env::var_os("MOO_GUI_PREVIEW").map(PathBuf::from) {
            fs::create_dir_all(&dir).unwrap();
            guardar_bmp_gui(&dir.join(format!("aro-{nombre}.bmp")), &pixels, w, h);
        }
        pixels
    };
    let inicio = capturar(&app, "inicio", (14, 18), &mut imgui);
    arrastrar(&mut app, mp.cps, 14, 6, &mut imgui);
    let minimo = capturar(&app, "minimo", (6, 18), &mut imgui);
    arrastrar(&mut app, mp.cps_max, 18, 23, &mut imgui);
    let maximo = capturar(&app, "maximo", (6, 23), &mut imgui);
    // Solo cambia el arco. Excluir el texto numérico y las barras evita falsos positivos.
    let m = mp.medallon;
    for (antes, despues, extremo) in [(&inicio, &minimo, "mínimo"), (&minimo, &maximo, "máximo")]
    {
        let mut cambios = 0;
        for y in m.t..m.b {
            for x in m.l..m.r {
                let dx = 2 * x - (m.l + m.r);
                let dy = 2 * y - (m.t + m.b);
                if dx * dx + dy * dy < (m.ancho() * 4 / 5).pow(2) {
                    continue;
                }
                let p = ((y * w + x) * 4) as usize;
                if antes[p..p + 3] != despues[p..p + 3] {
                    cambios += 1;
                }
            }
        }
        assert!(
            cambios > 100,
            "{extremo}: solo cambiaron {cambios} píxeles del aro"
        );
    }
}

pub(crate) fn verificar_marcadores_reales(scene: visible::Screen, legacy: bool) -> bool {
    let _guard = IMGUI.lock().unwrap_or_else(|e| e.into_inner());
    let mut imgui = ImguiRenderer::new().unwrap();
    let mut app = prueba("ipc-live");
    app.st.menu_abierto = false;
    app.st.config =
        Config::parsear(r#"{"visual_player_esp_health":1,"visual_name_tags_health":1}"#);
    let empty = render_gui(&app, &mut imgui);
    app.scene = scene;
    let result = render_gui(&app, &mut imgui);
    if let Some(dir) = std::env::var_os("MOO_GUI_PREVIEW").map(PathBuf::from) {
        fs::create_dir_all(&dir).unwrap();
        let file = if legacy {
            "ipc-marker-v5.bmp"
        } else {
            "ipc-marker.bmp"
        };
        guardar_bmp_gui(&dir.join(file), &result, 854, 480);
    }
    let changed = |x: usize, y: usize| {
        let pixel = (y * 854 + x) * 4;
        result[pixel..pixel + 3] != empty[pixel..pixel + 3]
    };
    // With a 48 px marker the projected 14/20 HP must fill 34 px.
    let verde = (216..264)
        .filter(|&y| {
            let p = (y * 854 + 401) * 4;
            changed(401, y) && result[p + 1] > result[p + 2] && result[p + 1] > result[p]
        })
        .count();
    (if legacy {
        verde == 0
    } else {
        (32..=35).contains(&verde)
    }) && (212..269)
        .filter(|&y| (402..411).any(|x| changed(x, y)))
        .count()
        > 25
}

#[test]
fn los_indicadores_se_ocultan_al_abrir_el_menu() {
    let _guard = IMGUI.lock().unwrap_or_else(|e| e.into_inner());
    let mut imgui = ImguiRenderer::new().unwrap();
    let mut app = prueba("hud-markers");
    app.st.menu_abierto = false;
    let clean = render_gui(&app, &mut imgui);
    let rows="player,3200,4800,600,3400,Example\npoint,4300,4700,0,0,0\npoint,4500,4400,0,0,0\npoint,4700,4200,0,0,0\nitem,5700,6800,300,500,Apple\nprojectile,6120,3200,0,0,Incoming\nblock,5000,5600,650,1000,Stone  3.5 m\nchest,7400,5400,650,1000,Chest  4.5 m\nping,0,0,0,0,70\n";
    app.scene = visible::Screen::sample(rows);
    let preview = render_gui(&app, &mut imgui);
    assert!(clean != preview);
    if let Some(dir) = std::env::var_os("MOO_GUI_PREVIEW").map(PathBuf::from) {
        fs::create_dir_all(&dir).unwrap();
        guardar_bmp_gui(&dir.join("hud-markers.bmp"), &preview, 854, 480);
    }
    app.st.menu_abierto = true;
    let with_menu = render_gui(&app, &mut imgui);
    app.scene = visible::Screen::default();
    assert!(with_menu == render_gui(&app, &mut imgui));
}

#[test]
fn el_editor_refleja_las_tres_opciones_del_hud() {
    let _guard = IMGUI.lock().unwrap_or_else(|e| e.into_inner());
    let mut imgui = ImguiRenderer::new().unwrap();
    let mut app = prueba("editor-hud");
    app.st.pestana = Categoria::Hud;
    app.st.geometria = (0, 0, 1000, 560);
    let c = layout_hud_pagina(&layout_panel(1000, 560), 0).previa;
    assert!(c.ancho() > 350);
    let cfg = &mut app.st.config;
    cfg.acento = crate::config::Color::new(87, 215, 242);
    cfg.watermark = false;
    cfg.keystrokes = false;
    cfg.arraylist = false;
    modules::actualizar_puente(Some(bridge::Features {
        modules: Some(u32::MAX & !2),
        hud: HudProtocol::WithPreferences,
        ..Default::default()
    }));
    for id in ["fullbright", "name_tags", "notifications", "safe_walk"] {
        let i = indice_por_id(id).unwrap();
        if !cfg.modulo_activo(i) {
            cfg.alternar_modulo(i);
        }
    }
    let mut anterior = render_gui(&app, &mut imgui);
    for n in 0..3 {
        match n {
            0 => app.st.config.watermark = true,
            1 => app.st.config.keystrokes = true,
            _ => app.st.config.arraylist = true,
        }
        let actual = render_gui(&app, &mut imgui);
        let diferencias = (c.t..c.b)
            .map(|y| {
                let rango = (y * 1000 + c.l) as usize * 4..(y * 1000 + c.r) as usize * 4;
                actual[rango.clone()]
                    .iter()
                    .zip(&anterior[rango])
                    .filter(|(a, b)| a != b)
                    .count()
            })
            .sum::<usize>();
        assert!(
            diferencias > 500,
            "cambio {n}, {diferencias} canales distintos"
        );
        anterior = actual;
    }
    if let Some(dir) = std::env::var_os("MOO_GUI_PREVIEW").map(PathBuf::from) {
        fs::create_dir_all(&dir).unwrap();
        guardar_bmp_gui(&dir.join("hud-editor.bmp"), &anterior, 1000, 560);
        app.st.menu_abierto = false;
        app.avisar("Safe Walk enabled");
        let captura = render_fondo(&app, &mut imgui, true);
        guardar_bmp_gui(&dir.join("hud-showcase.bmp"), &captura, 1000, 560);
    }
    modules::actualizar_puente(None);
}

fn render_gui(app: &App, imgui: &mut ImguiRenderer) -> Vec<u8> {
    render_fondo(app, imgui, false)
}
fn render_fondo(app: &App, imgui: &mut ImguiRenderer, paisaje: bool) -> Vec<u8> {
    use std::ptr::null_mut;
    use windows_sys::Win32::Graphics::Gdi::*;
    let (_, _, w, h) = app.st.geometria;
    let mut info = BITMAPINFO::default();
    info.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
    info.bmiHeader.biWidth = w;
    info.bmiHeader.biHeight = -h;
    info.bmiHeader.biPlanes = 1;
    info.bmiHeader.biBitCount = 32;
    info.bmiHeader.biCompression = BI_RGB;
    unsafe {
        let dc = CreateCompatibleDC(null_mut());
        assert!(!dc.is_null());
        let mut bits = null_mut();
        let bitmap = CreateDIBSection(dc, &info, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
        assert!(!bitmap.is_null());
        let anterior = SelectObject(dc, bitmap);
        app.pintar(dc, w, h);
        GdiFlush();
        let pixels = std::slice::from_raw_parts_mut(bits as *mut u8, (w * h * 4) as usize);
        imgui.render(pixels, w, h, |ui| app.pintar_imgui(ui, w, h));
        let mut copia = pixels.to_vec();
        if paisaje {
            hud::paisaje(dc, Caja::nueva(0, 0, w, h));
            GdiFlush();
            for (out, sky) in copia.chunks_exact_mut(4).zip(pixels.chunks_exact(4)) {
                if out[..3] == [255, 0, 255] {
                    out.copy_from_slice(sky);
                }
            }
        }
        SelectObject(dc, anterior);
        DeleteObject(bitmap);
        DeleteDC(dc);
        copia
    }
}

fn guardar_bmp_gui(ruta: &std::path::Path, pixels: &[u8], w: i32, h: i32) {
    let mut bmp = Vec::with_capacity(54 + pixels.len());
    bmp.extend_from_slice(b"BM");
    bmp.extend_from_slice(&(54 + pixels.len() as u32).to_le_bytes());
    bmp.extend_from_slice(&0u32.to_le_bytes());
    bmp.extend_from_slice(&54u32.to_le_bytes());
    bmp.extend_from_slice(&40u32.to_le_bytes());
    bmp.extend_from_slice(&w.to_le_bytes());
    bmp.extend_from_slice(&(-h).to_le_bytes());
    bmp.extend_from_slice(&1u16.to_le_bytes());
    bmp.extend_from_slice(&32u16.to_le_bytes());
    bmp.extend_from_slice(&0u32.to_le_bytes());
    bmp.extend_from_slice(&(pixels.len() as u32).to_le_bytes());
    for _ in 0..4 {
        bmp.extend_from_slice(&0u32.to_le_bytes());
    }
    bmp.extend_from_slice(pixels);
    fs::write(ruta, bmp).unwrap();
}

#[test]
#[ignore = "Comprueba perfiles locales de Slinky sin cambiar preferencias ni archivos"]
fn lectura_de_los_perfiles_instalados() {
    let rutas = perfiles::listar();
    for ruta in &rutas {
        let mut cfg = Config::default();
        let original = fs::read(ruta).unwrap();
        let n = perfiles::importar(ruta, &mut cfg).unwrap();
        assert!(n > 0 && n <= MODULOS.len());
        assert_eq!(cfg, Config::parsear(&cfg.a_json()));
        assert_eq!(fs::read(ruta).unwrap(), original);
    }
    println!("{} perfiles comprobados", rutas.len());
}
