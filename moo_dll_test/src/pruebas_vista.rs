use crate::carga_dll::Modulo;
use crate::login::{show, Accion, EstadoCliente, Vista};
use eframe::egui::*;

fn pintar(
    ctx: &Context,
    events: Vec<Event>,
    estado_cliente: EstadoCliente,
) -> (Accion, Vec<(String, Rect)>) {
    let entrada = RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(420., 580.))),
        events,
        ..Default::default()
    };
    let mut accion = Accion::Nada;
    let salida = ctx.run(entrada, |ctx| {
        accion = show(
            ctx,
            Vista::Miembro,
            None,
            Some("cuenta_de_prueba"),
            crate::Idioma::En,
            false,
            None,
            estado_cliente,
        );
    });
    let mut textos = Vec::new();
    for forma in &salida.shapes {
        if let Shape::Text(t) = &forma.shape {
            let texto = t.galley.job.text.clone();
            let rect = t.galley.rect.translate(t.pos.to_vec2());
            textos.push((texto, rect));
        }
    }
    (accion, textos)
}

#[test]
fn miembro_muestra_slinky_arriba_mooclient_abajo_y_cierre_de_sesion() {
    let ctx = Context::default();
    crate::estilo::instalar(&ctx);
    let (accion, textos) = pintar(&ctx, vec![], EstadoCliente::Elegir);
    assert_eq!(accion, Accion::Nada);

    let mut cierre = false;
    for (texto, _) in &textos {
        cierre |= texto == "Sign out";
        let aviso = texto.to_lowercase();
        assert!(
            !["expir", "remaining", "countdown", "caduc", "vence"]
                .iter()
                .any(|s| aviso.contains(*s)),
            "{texto}"
        );
        assert!(
            !texto
                .as_bytes()
                .windows(3)
                .any(|w| { w[0].is_ascii_digit() && w[1] == b':' && w[2].is_ascii_digit() }),
            "{texto}"
        );
    }
    assert!(cierre, "Falta el botón de cierre de sesión");
    for prohibida in [
        "Injects Slinky into your game.",
        "HUD, Right Shift menu & settings.",
        "Inyecta Slinky en tu juego.",
        "HUD, menú Right Shift y ajustes.",
    ] {
        assert!(
            !textos.iter().any(|(texto, _)| texto == prohibida),
            "La vista de miembro no debe mostrar descripciones: {prohibida}"
        );
    }
    assert_eq!(
        textos.iter().filter(|(texto, _)| texto == "Slinky").count(),
        1
    );
    assert_eq!(
        textos
            .iter()
            .filter(|(texto, _)| texto == "MooClient")
            .count(),
        1
    );

    let pos_de = |nombre: &str| {
        textos
            .iter()
            .find(|(t, _)| t == nombre)
            .map(|(_, r)| r.center())
            .unwrap_or_else(|| panic!("Falta el texto {nombre}"))
    };
    let slinky = pos_de("Slinky");
    let moo = pos_de("MooClient");
    let salir = pos_de("Sign out");
    assert!(
        slinky.y < moo.y,
        "Slinky debe estar arriba de MooClient: {slinky:?} vs {moo:?}"
    );
    assert!(
        moo.y < salir.y,
        "El cierre de sesión debe quedar debajo de las opciones: {moo:?} vs {salir:?}"
    );

    let clic = |pos: Pos2| {
        let boton = |pressed| Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        };
        let (a, _) = pintar(
            &ctx,
            vec![Event::PointerMoved(pos), boton(true)],
            EstadoCliente::Elegir,
        );
        assert_eq!(a, Accion::Nada);
        let (b, _) = pintar(&ctx, vec![boton(false)], EstadoCliente::Elegir);
        let _ = pintar(&ctx, vec![], EstadoCliente::Elegir);
        b
    };
    assert_eq!(clic(slinky), Accion::ElegirModulo(Modulo::Slinky));
    assert_eq!(clic(moo), Accion::ElegirModulo(Modulo::MooClient));
    assert_eq!(clic(salir), Accion::CerrarSesion);
}

#[test]
fn miembro_muestra_el_estado_de_cada_opcion() {
    let ctx = Context::default();
    crate::estilo::instalar(&ctx);
    let (_, cargando) = pintar(&ctx, vec![], EstadoCliente::Cargando(Modulo::Slinky));
    let inyectando = cargando
        .iter()
        .find(|(t, _)| t == "Injecting…")
        .map(|(_, r)| *r)
        .expect("La opción en carga debe indicarlo");
    assert!(!cargando.iter().any(|(t, _)| t == "Active"));
    let (_, cargado) = pintar(&ctx, vec![], EstadoCliente::Cargado(Modulo::MooClient));
    assert!(!cargado
        .iter()
        .any(|(texto, _)| texto == "Shift derecho en el juego" || texto == "Right Shift in game"));
    let activo = cargado
        .iter()
        .find(|(t, _)| t == "Active")
        .map(|(_, r)| *r)
        .expect("La opción cargada debe indicarlo");
    assert!(!cargado.iter().any(|(t, _)| t == "Injecting…"));
    assert!(inyectando.center().y < activo.center().y);
}

#[test]
fn atajos_de_acceso_no_cierran_la_sesion() {
    let ctx = Context::default();
    crate::estilo::instalar(&ctx);
    let accion = |vista, key, repeat| {
        let mut salida = Accion::Nada;
        let evento = Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat,
            modifiers: Modifiers::NONE,
        };
        let _ = ctx.run(
            RawInput {
                events: vec![evento],
                ..Default::default()
            },
            |ctx| {
                salida = show(
                    ctx,
                    vista,
                    None,
                    None,
                    crate::Idioma::Es,
                    false,
                    None,
                    EstadoCliente::Elegir,
                );
            },
        );
        let _ = ctx.run(
            RawInput {
                events: vec![Event::Key {
                    key,
                    physical_key: None,
                    pressed: false,
                    repeat: false,
                    modifiers: Modifiers::NONE,
                }],
                ..Default::default()
            },
            |_| {},
        );
        salida
    };
    assert_eq!(accion(Vista::Esperando, Key::R, false), Accion::Principal);
    assert_eq!(
        accion(Vista::Esperando, Key::Enter, false),
        Accion::Principal
    );
    assert_eq!(accion(Vista::Cuenta, Key::R, false), Accion::Nada);
    assert_eq!(accion(Vista::Membresia, Key::Enter, false), Accion::Nada);
    for v in [
        Vista::Esperando,
        Vista::Abriendo,
        Vista::Cuenta,
        Vista::Membresia,
        Vista::Ayuda,
    ] {
        assert_eq!(accion(v, Key::Escape, false), Accion::Cancelar);
    }
    for k in [Key::R, Key::Escape, Key::Enter] {
        assert_eq!(accion(Vista::Miembro, k, false), Accion::Nada);
    }
}
#[test]
fn vistas_bilingues_y_textos_en_pantalla_estrecha() {
    use crate::{acceso::Error, idioma::Aviso, Idioma};
    let ctx = Context::default();
    crate::estilo::instalar(&ctx);
    for idioma in [Idioma::Es, Idioma::En] {
        for (vista, msg, estado_cliente) in [
            (Vista::Iniciar, None, EstadoCliente::Elegir),
            (
                Vista::Iniciar,
                Some(Aviso::Acceso(Error::NoMiembro)),
                EstadoCliente::Elegir,
            ),
            (
                Vista::Iniciar,
                Some(Aviso::Acceso(Error::Conexion)),
                EstadoCliente::Elegir,
            ),
            (Vista::Ayuda, Some(Aviso::Copiado), EstadoCliente::Elegir),
            (Vista::Abriendo, None, EstadoCliente::Elegir),
            (Vista::Esperando, None, EstadoCliente::Elegir),
            (Vista::Cuenta, None, EstadoCliente::Elegir),
            (Vista::Membresia, None, EstadoCliente::Elegir),
            (Vista::Miembro, Some(Aviso::Guardar), EstadoCliente::Elegir),
            (
                Vista::Miembro,
                None,
                EstadoCliente::Cargando(Modulo::Slinky),
            ),
            (
                Vista::Miembro,
                None,
                EstadoCliente::Cargado(Modulo::MooClient),
            ),
        ] {
            for width in [720., 320.] {
                let output = ctx.run(
                    RawInput {
                        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(width, 720.))),
                        ..Default::default()
                    },
                    |ctx| {
                        show(
                            ctx,
                            vista,
                            msg.as_ref(),
                            (vista == Vista::Miembro).then_some("cuenta_de_prueba"),
                            idioma,
                            false,
                            None,
                            estado_cliente,
                        );
                    },
                );
                let mut titulo = false;
                for s in &output.shapes {
                    if let Shape::Text(txt) = &s.shape {
                        let texto = &txt.galley.job.text;
                        titulo |= texto == "Moo Client";
                        let rect = txt.galley.rect.translate(txt.pos.to_vec2());
                        assert!(
                            rect.left() >= -0.5 && rect.right() <= width + 0.5,
                            "{vista:?} {estado_cliente:?} {texto} {width} {rect:?}"
                        );
                    }
                }
                assert!(titulo);
            }
        }
    }
}
