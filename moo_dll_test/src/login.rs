use eframe::egui::{
    epaint::{CubicBezierShape, EllipseShape},
    *,
};
use std::time::{Duration, Instant};

fn cow(p: &Painter, center: Pos2) {
    let ink = Color32::from_gray(202);
    for side in [-1., 1.] {
        let at = |x: f32, y: f32| center + vec2(side * x, y);
        let line = |a, b| {
            p.line_segment([a, b], Stroke::new(4_f32, ink));
        };
        for (points, width) in [
            ([(27., -17.), (65., -42.), (80., -13.), (45., 2.)], 2.5),
            (
                [(30., -25.), (65., -80.), (35., -95.), (34., -56.)],
                2.5_f32,
            ),
            ([(43., -38.), (52., 30.), (25., 53.), (0., 51.)], 3.),
        ] {
            p.add(CubicBezierShape::from_points_stroke(
                points.map(|(x, y)| at(x, y)),
                false,
                Color32::TRANSPARENT,
                Stroke::new(width, ink),
            ));
        }
        line(at(17., -10.), at(30., 4.));
        line(at(30., -10.), at(17., 4.));
        p.circle_filled(at(12., 31.), 4., ink);
    }
    p.line_segment(
        [center + vec2(-43., -38.), center + vec2(43., -38.)],
        Stroke::new(2.5_f32, ink),
    );
    p.add(EllipseShape::stroke(
        center + vec2(0., 32.),
        vec2(27., 17.),
        Stroke::new(2.5_f32, ink),
    ));
}

use crate::{
    estilo,
    idioma::{Aviso, Idioma},
};
#[derive(Clone, Copy, PartialEq, Debug, Eq, Hash)]
pub enum Vista {
    Iniciar,
    Abriendo,
    Esperando,
    Cuenta,
    Membresia,
    Miembro,
    Ayuda,
}
impl Vista {
    pub fn en_curso(self) -> bool {
        matches!(
            self,
            Self::Abriendo | Self::Esperando | Self::Cuenta | Self::Membresia
        )
    }
}

#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub enum Accion {
    #[default]
    Nada,
    Principal,
    Ayuda,
    Cancelar,
    Idioma,
    CerrarNotificacion,
    ReintentarPerfil,
    ElegirModulo(crate::carga_dll::Modulo),
    CerrarSesion,
}

/// Estado de las dos opciones de carga que se ofrecen tras verificar la
/// membresía: Slinky (arriba) y MooClient (abajo).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum EstadoCliente {
    #[default]
    Elegir,
    Cargando(crate::carga_dll::Modulo),
    Cargado(crate::carga_dll::Modulo),
    ActualizarPuente,
    ReintentarPerfil,
    PuenteBasico,
    PuenteAnterior,
    EntrarMundo,
    ErrorPuente,
    SinPuente,
}

#[derive(Clone)]
pub struct Notificacion {
    titulo: String,
    cuerpo: String,
    expira: Instant,
}

impl Notificacion {
    pub fn nueva(titulo: impl Into<String>, cuerpo: impl Into<String>, duracion: Duration) -> Self {
        Self {
            titulo: titulo.into(),
            cuerpo: cuerpo.into(),
            expira: Instant::now() + duracion,
        }
    }
    pub fn vigente(&self) -> bool {
        Instant::now() < self.expira
    }
    pub fn titulo(&self) -> &str {
        &self.titulo
    }
    pub fn cuerpo(&self) -> &str {
        &self.cuerpo
    }
}

fn atajo(ctx: &Context, vista: Vista) -> Accion {
    let pulsada = |key| {
        ctx.input(|i|i.events.iter().any(|ev| matches!(ev,Event::Key {key:k,pressed:true,repeat:false,modifiers,..} if *k==key && modifiers.is_none())))
    };
    if (vista.en_curso() || vista == Vista::Ayuda) && pulsada(Key::Escape) {
        return Accion::Cancelar;
    }
    if matches!(vista, Vista::Iniciar | Vista::Esperando)
        && ((vista == Vista::Esperando && pulsada(Key::R))
            || (ctx.memory(|m| m.focused().is_none()) && pulsada(Key::Enter)))
    {
        return Accion::Principal;
    }
    Accion::Nada
}

fn control(ui: &mut Ui, id: Id, r: Rect, name: &str) -> Response {
    let b = ui
        .interact(r, id, Sense::click())
        .on_hover_cursor(CursorIcon::PointingHand);
    if b.gained_focus() {
        b.scroll_to_me(None);
    }
    b.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, name));
    b
}

fn barra(ui: &mut Ui, vista: Vista, idioma: Idioma) -> Accion {
    let t = |es, en| idioma.texto(es, en);
    let gray = Color32::from_gray;
    let mut salida = Accion::Nada;
    let ini = ui.max_rect().left_top();
    let fin = ui.max_rect().right_top();
    let p = ui.painter().clone();
    let zona = Rect::from_min_max(ini + vec2(105., 0.), fin + vec2(-98., 47.));
    if zona.is_positive()
        && ui
            .interact(zona, ui.id().with("drag"), Sense::drag())
            .drag_started()
    {
        ui.ctx().send_viewport_cmd(ViewportCommand::StartDrag);
    }
    for i in 0..4 {
        let (c, rotulo, ayuda) = match i {
            0 if vista == Vista::Ayuda => (ini + vec2(28., 26.), "←", t("Volver", "Back")),
            0 if vista == Vista::Iniciar => (
                ini + vec2(28., 26.),
                "?",
                t("Ayuda de Discord", "Discord help"),
            ),
            0 => continue,
            1 => (
                ini + vec2(
                    if matches!(vista, Vista::Iniciar | Vista::Ayuda) {
                        72.
                    } else {
                        28.
                    },
                    26.,
                ),
                t("EN", "ES"),
                t("Switch to English", "Cambiar a español"),
            ),
            2 => (fin + vec2(-72., 26.), "", t("Minimizar", "Minimize")),
            _ => (fin + vec2(-28., 26.), "", t("Cerrar", "Close")),
        };
        let caja = Rect::from_center_size(c, vec2(36., 34.));
        let b = control(ui, ui.id().with(("barra", i)), caja, ayuda);
        p.rect(
            caja,
            8.,
            gray(if b.hovered() || b.has_focus() { 44 } else { 21 }),
            if b.has_focus() {
                Stroke::new(2_f32, gray(214))
            } else {
                Stroke::NONE
            },
        );
        let linea = |v: Vec2| {
            p.line_segment([c - v, c + v], Stroke::new(1.6_f32, gray(224)));
        };
        match i {
            2 => linea(vec2(6., 0.)),
            3 => {
                linea(vec2(5., 5.));
                linea(vec2(-5., 5.));
            }
            _ => {
                p.text(
                    c,
                    Align2::CENTER_CENTER,
                    rotulo,
                    estilo::destacado(if i == 0 { 18. } else { 13. }),
                    gray(232),
                );
            }
        }
        if b.clicked() {
            match i {
                0 => salida = Accion::Ayuda,
                1 => salida = Accion::Idioma,
                2 => ui.ctx().send_viewport_cmd(ViewportCommand::Minimized(true)),
                _ => ui.ctx().send_viewport_cmd(ViewportCommand::Close),
            }
        }
        b.on_hover_text(ayuda);
    }
    salida
}

// El ancho se calcula antes de pintar. En ventanas pequeñas el texto se envuelve
// y la zona de contenido se puede desplazar sin mover la barra de la ventana.
fn rotulo(ui: &mut Ui, s: &str, y: f32, fuente: FontId, tono: u8) -> f32 {
    if s.is_empty() {
        return y;
    }
    let r = ui.max_rect();
    let ancho = (r.width() - 32.).clamp(120., 560.);
    let mut trabajo = eframe::egui::text::LayoutJob::simple(
        s.to_owned(),
        fuente,
        Color32::from_gray(tono),
        ancho,
    );
    trabajo.halign = Align::Center;
    let galley = ui.painter().layout_job(trabajo);
    let alto = galley.size().y;
    let caja = Rect::from_center_size(pos2(r.center().x, y + alto * 0.5), galley.size());
    let label = ui.interact(caja, ui.id().with(("text", s)), Sense::hover());
    label.widget_info(|| WidgetInfo::labeled(WidgetType::Label, true, s));
    ui.painter()
        .galley(pos2(r.center().x, y), galley, Color32::from_gray(tono));
    y + alto
}

pub fn show(
    ctx: &Context,
    vista: Vista,
    aviso: Option<&Aviso>,
    cuenta: Option<&str>,
    idioma: Idioma,
    movimiento: bool,
    notificacion: Option<&Notificacion>,
    estado_cliente: EstadoCliente,
) -> Accion {
    let t = |es, en| idioma.texto(es, en);
    let gray = Color32::from_gray;
    let mut salida = atajo(ctx, vista);
    let error = matches!(aviso, Some(Aviso::Inicio | Aviso::Acceso(_))) && vista == Vista::Iniciar;
    let cancelar = t("Cancelar", "Cancel");
    let (encabezado, indicacion, detalle, boton) = match vista {
        Vista::Iniciar if error => (
            t("Acceso pendiente", "Sign-in incomplete"),
            aviso.unwrap().texto(idioma),
            "",
            t("Volver a intentar", "Try again"),
        ),
        Vista::Iniciar => (
            t("Te damos la bienvenida a", "Welcome to"),
            t(
                "Conecta tu cuenta de Discord.",
                "Connect your Discord account.",
            ),
            t(
                "Tu sesión se mantendrá en este equipo.",
                "You’ll stay signed in on this device.",
            ),
            t("Continuar con Discord", "Continue with Discord"),
        ),
        Vista::Abriendo => (
            t("Abriendo Discord", "Opening Discord"),
            t(
                "Se abrirá tu navegador predeterminado.",
                "Your default browser will open.",
            ),
            "",
            cancelar,
        ),
        Vista::Esperando => (
            t("Esperando a Discord", "Waiting for Discord"),
            t(
                "Autoriza a Moo Client en tu navegador.",
                "Authorize Moo Client in your browser.",
            ),
            t(
                "Después, vuelve a esta ventana.",
                "Then return to this window.",
            ),
            t("Reabrir el navegador", "Reopen browser"),
        ),
        Vista::Cuenta => (
            t("Verificando tu cuenta", "Checking your account"),
            t(
                "Discord recibió tu autorización.",
                "Discord received your approval.",
            ),
            "",
            cancelar,
        ),
        Vista::Membresia => (
            t("Comprobando membresía", "Checking membership"),
            t(
                "Verificamos que formas parte del servidor.",
                "Checking whether you belong to the server.",
            ),
            "",
            cancelar,
        ),
        Vista::Miembro => (
            t("Acceso concedido", "Access granted"),
            t("Sesión iniciada con Discord.", "Signed in with Discord."),
            "",
            t("Cerrar sesión", "Sign out"),
        ),
        // El detalle de Miembro se completa abajo con la cuenta verificada.
        Vista::Ayuda => (
            t("Ayuda de Discord", "Discord help"),
            t(
                "En Discord, autoriza a Moo y vuelve a esta ventana.",
                "Approve Moo in Discord and return to this window.",
            ),
            t(
                "Si aparece un error de redirección, copia esta URL para el administrador.",
                "For a redirect error, copy this URL for the administrator.",
            ),
            t("Copiar URL de retorno", "Copy redirect URL"),
        ),
    };
    let detalle = if vista == Vista::Miembro {
        cuenta
            .map(|usuario| format!("{}@{usuario}", t("Verificado como ", "Verified as ")))
            .unwrap_or_default()
    } else {
        detalle.to_owned()
    };
    CentralPanel::default()
        .frame(Frame::none().fill(gray(2)))
        .show(ctx, |ui| {
            let center = ui.max_rect().center();
            ui.painter().circle_filled(center, 170., gray(4));
            for i in 0..13 {
                ui.painter().circle_stroke(
                    center,
                    115. + 29. * i as f32,
                    Stroke::new(1.4_f32, gray(12 - i / 2)),
                );
            }
            let accion = barra(ui, vista, idioma);
            if accion != Accion::Nada {
                salida = accion;
            }
            ui.add_space(54.);
            let alto = ui.available_height();
            ScrollArea::vertical()
                .auto_shrink([false, false])
                .id_salt(vista)
                .show(ui, |ui| {
                    let r = ui.max_rect();
                    let centro = r.center().x;
                    let ancho = (r.width() - 32.).clamp(132., 376.);
                    let p = ui.painter().clone();
                    let pt = |y| pos2(centro, y);
                    let compacto = alto < 590. || r.width() < 420.;
                    let logo_y = r.top()
                        + if vista == Vista::Miembro {
                            if compacto {
                                74.
                            } else {
                                150.
                            }
                        } else if compacto {
                            98.
                        } else {
                            181.
                        };
                    cow(&p, pt(logo_y));
                    let encabezado_y = logo_y + if compacto { 64. } else { 75. };
                    let mut y = rotulo(
                        ui,
                        encabezado,
                        encabezado_y,
                        FontId::proportional(if compacto { 16. } else { 18. }),
                        224,
                    );
                    y = rotulo(
                        ui,
                        "Moo Client",
                        y + if compacto { 4. } else { 7. },
                        estilo::destacado(if compacto { 32. } else { 42. }),
                        245,
                    );
                    if vista.en_curso() {
                        let fase = match vista {
                            Vista::Abriendo => 0,
                            Vista::Esperando => 1,
                            Vista::Cuenta => 2,
                            _ => 3,
                        };
                        let avanzar = if movimiento {
                            ctx.animate_value_with_time(Id::new("progreso"), fase as f32, 0.18)
                        } else {
                            fase as f32
                        };
                        for i in 0..3 {
                            let x = centro - 49. + i as f32 * 35.;
                            let base = Rect::from_min_size(pos2(x, y + 8.), vec2(28., 3.));
                            p.rect_filled(base, 2., gray(62));
                            let w = 28. * (avanzar - i as f32).clamp(0., 1.);
                            if w > 0. {
                                p.rect_filled(
                                    Rect::from_min_size(base.min, vec2(w, 3.)),
                                    2.,
                                    gray(218),
                                );
                            }
                        }
                    }
                    y = rotulo(
                        ui,
                        indicacion,
                        y + if compacto { 16. } else { 19. },
                        FontId::proportional(if compacto { 14.5 } else { 16. }),
                        if error { 227 } else { 190 },
                    );
                    y = rotulo(
                        ui,
                        &detalle,
                        y + if compacto { 1. } else { 2. },
                        FontId::proportional(if compacto { 14.5 } else { 16. }),
                        188,
                    );
                    if vista == Vista::Ayuda {
                        y = rotulo(
                            ui,
                            crate::acceso::RETORNO,
                            y + 8.,
                            FontId::proportional(if compacto { 13. } else { 14. }),
                            218,
                        );
                    }
                    let (gap_boton, min_boton, alto_boton, fuente_boton, ancho_boton) = if compacto
                    {
                        (
                            12.,
                            if vista == Vista::Miembro { 190. } else { 228. },
                            38.,
                            14.5,
                            208.,
                        )
                    } else {
                        (
                            17.,
                            if vista == Vista::Miembro { 210. } else { 250. },
                            44.,
                            16.,
                            284.,
                        )
                    };
                    y = (y + gap_boton).max(logo_y + min_boton);
                    if vista == Vista::Miembro {
                        // Dos opciones: Slinky arriba y MooClient abajo.
                        let opciones: [(crate::carga_dll::Modulo, &str); 2] = [
                            (crate::carga_dll::Modulo::Slinky, "Slinky"),
                            (crate::carga_dll::Modulo::MooClient, "MooClient"),
                        ];
                        let alto_opcion = if compacto { 44. } else { 52. };
                        let sep_opcion = if compacto { 8. } else { 12. };
                        for (i, (modulo, nombre)) in opciones.into_iter().enumerate() {
                            let rect = Rect::from_center_size(
                                pt(y + alto_opcion / 2.),
                                vec2(ancho, alto_opcion),
                            );
                            let retry = estado_cliente == EstadoCliente::ReintentarPerfil
                                && modulo == crate::carga_dll::Modulo::MooClient;
                            let mut main_rect = rect;
                            if retry {
                                main_rect.max.x -= 106.;
                            }
                            let b =
                                control(ui, ui.id().with(("opcion", vista, i)), main_rect, nombre);
                            let activo = b.hovered() || b.has_focus();
                            let f = if movimiento {
                                ctx.animate_bool_with_time(b.id, activo, 0.16)
                            } else {
                                u8::from(activo) as f32
                            };
                            let relleno = gray(if b.is_pointer_button_down_on() {
                                40
                            } else {
                                (17. + 12. * f) as u8
                            });
                            p.rect(
                                rect,
                                10.,
                                relleno,
                                Stroke::new(
                                    if b.has_focus() { 2_f32 } else { 1.2_f32 },
                                    gray(if b.has_focus() {
                                        238
                                    } else {
                                        (58. + 70. * f) as u8
                                    }),
                                ),
                            );
                            let acento = Rect::from_min_size(
                                rect.left_top() + vec2(0., 10.),
                                vec2(3., rect.height() - 20.),
                            );
                            p.rect_filled(acento, 1., gray((118. + 106. * f) as u8));
                            let x_texto = rect.left() + 18.;
                            let y_titulo = rect.center().y;
                            p.text(
                                pos2(x_texto, y_titulo),
                                Align2::LEFT_CENTER,
                                nombre,
                                estilo::destacado(if compacto { 15. } else { 16. }),
                                gray(244),
                            );
                            let (etiqueta_estado, color_estado, fuente_estado) =
                                match estado_cliente {
                                    EstadoCliente::ReintentarPerfil if retry => {
                                        let retry_rect = Rect::from_min_max(
                                            pos2(main_rect.right(), rect.top()),
                                            rect.right_bottom(),
                                        )
                                        .shrink(5.);
                                        let label = t("Reintentar", "Retry");
                                        let action = control(
                                            ui,
                                            ui.id().with("retry-profile"),
                                            retry_rect,
                                            label,
                                        );
                                        let focused = action.hovered() || action.has_focus();
                                        p.rect_filled(
                                            retry_rect,
                                            7.,
                                            if focused { gray(84) } else { gray(45) },
                                        );
                                        if action.clicked() {
                                            salida = Accion::ReintentarPerfil;
                                        }
                                        (
                                            label,
                                            Color32::from_rgb(248, 198, 119),
                                            FontId::proportional(12.),
                                        )
                                    }
                                    EstadoCliente::PuenteAnterior
                                        if modulo == crate::carga_dll::Modulo::MooClient =>
                                    {
                                        (
                                            t("Activo · anterior v6", "Active · previous v6"),
                                            Color32::from_rgb(245, 204, 145),
                                            FontId::proportional(12.),
                                        )
                                    }
                                    EstadoCliente::PuenteBasico
                                        if modulo == crate::carga_dll::Modulo::MooClient =>
                                    {
                                        (
                                            t("Activo · básico v5", "Active · basic v5"),
                                            Color32::from_rgb(132, 224, 160),
                                            FontId::proportional(12.),
                                        )
                                    }
                                    EstadoCliente::EntrarMundo
                                        if modulo == crate::carga_dll::Modulo::MooClient =>
                                    {
                                        (
                                            t("Entra a un mundo", "Join a world"),
                                            gray(215),
                                            FontId::proportional(12.),
                                        )
                                    }
                                    EstadoCliente::ErrorPuente
                                        if modulo == crate::carga_dll::Modulo::MooClient =>
                                    {
                                        (
                                            t("Error del puente", "Bridge error"),
                                            Color32::from_rgb(255, 155, 140),
                                            FontId::proportional(12.),
                                        )
                                    }
                                    EstadoCliente::SinPuente
                                        if modulo == crate::carga_dll::Modulo::MooClient =>
                                    {
                                        (
                                            t("Sin conexión", "Disconnected"),
                                            Color32::from_rgb(248, 198, 119),
                                            FontId::proportional(12.),
                                        )
                                    }
                                    EstadoCliente::ActualizarPuente
                                        if modulo == crate::carga_dll::Modulo::MooClient =>
                                    {
                                        (
                                            t("Reinicia Lunar", "Restart Lunar"),
                                            Color32::from_rgb(248, 198, 119),
                                            FontId::proportional(if compacto { 11.5 } else { 12. }),
                                        )
                                    }
                                    EstadoCliente::Cargando(
                                        crate::carga_dll::Modulo::MooClient,
                                    ) if modulo == crate::carga_dll::Modulo::MooClient => (
                                        t("Esperando puente…", "Waiting for bridge…"),
                                        gray(204),
                                        FontId::proportional(if compacto { 11.5 } else { 12. }),
                                    ),
                                    EstadoCliente::Cargando(m) if m == modulo => (
                                        t("Inyectando…", "Injecting…"),
                                        gray(204),
                                        FontId::proportional(if compacto { 11.5 } else { 12. }),
                                    ),
                                    EstadoCliente::Cargado(m) if m == modulo => (
                                        t("Activo", "Active"),
                                        Color32::from_rgb(132, 224, 160),
                                        FontId::proportional(if compacto { 11.5 } else { 12. }),
                                    ),
                                    _ => (
                                        "→",
                                        gray(170),
                                        estilo::destacado(if compacto { 14. } else { 15. }),
                                    ),
                                };
                            p.text(
                                pos2(rect.right() - if retry { 53. } else { 16. }, y_titulo),
                                if retry {
                                    Align2::CENTER_CENTER
                                } else {
                                    Align2::RIGHT_CENTER
                                },
                                etiqueta_estado,
                                fuente_estado,
                                color_estado,
                            );
                            if b.clicked() {
                                salida = Accion::ElegirModulo(modulo);
                            }
                            y += alto_opcion + sep_opcion;
                        }
                        let alto_salir = if compacto { 34. } else { 40. };
                        let ancho_salir = ancho.min(if compacto { 176. } else { 208. });
                        let rect = Rect::from_center_size(
                            pt(y + 4. + alto_salir / 2.),
                            vec2(ancho_salir, alto_salir),
                        );
                        let b = control(
                            ui,
                            ui.id().with(("cerrar_sesion", vista)),
                            rect,
                            t("Cerrar sesión", "Sign out"),
                        );
                        let activo = b.hovered() || b.has_focus();
                        p.rect(
                            rect,
                            (alto_salir * 0.29).round(),
                            gray(if b.is_pointer_button_down_on() {
                                30
                            } else if activo {
                                22
                            } else {
                                10
                            }),
                            Stroke::new(
                                if b.has_focus() { 2_f32 } else { 1.2_f32 },
                                gray(if b.has_focus() {
                                    238
                                } else if activo {
                                    150
                                } else {
                                    78
                                }),
                            ),
                        );
                        p.text(
                            rect.center(),
                            Align2::CENTER_CENTER,
                            t("Cerrar sesión", "Sign out"),
                            estilo::destacado(if compacto { 14. } else { 15. }),
                            gray(226),
                        );
                        if b.clicked() {
                            salida = Accion::CerrarSesion;
                        }
                        y = rect.bottom();
                    } else {
                        let rect = Rect::from_center_size(
                            pt(y + alto_boton / 2.),
                            vec2(ancho_boton, alto_boton),
                        );
                        let b = control(ui, ui.id().with(("primary", vista)), rect, boton);
                        let activo = b.hovered() || b.has_focus();
                        let f = if movimiento {
                            ctx.animate_bool_with_time(b.id, activo, 0.16)
                        } else {
                            u8::from(activo) as f32
                        };
                        let relleno = gray(if b.is_pointer_button_down_on() {
                            48
                        } else {
                            (22. + 14. * f) as u8
                        });
                        p.rect(
                            rect,
                            (alto_boton * 0.29).round(),
                            relleno,
                            Stroke::new(
                                if b.has_focus() { 2_f32 } else { 1.2_f32 },
                                gray(if b.has_focus() { 238 } else { 112 }),
                            ),
                        );
                        if vista == Vista::Iniciar && ancho_boton >= 260. {
                            let c = rect.left_center() + vec2(32., 0.);
                            p.circle_filled(c, 9.5, gray(235));
                            for x in [-3.5, 3.5] {
                                p.circle_filled(c + vec2(x, 0.), 2., relleno);
                            }
                            for dy in [-4.5, 4.5] {
                                p.line_segment(
                                    [
                                        rect.right_center() + vec2(-25., dy),
                                        rect.right_center() + vec2(-19., 0.),
                                    ],
                                    Stroke::new(1.8_f32, gray(228)),
                                );
                            }
                        }
                        p.text(
                            rect.center(),
                            Align2::CENTER_CENTER,
                            boton,
                            estilo::destacado(fuente_boton),
                            gray(245),
                        );
                        if b.clicked() {
                            salida = Accion::Principal;
                        }
                        y += alto_boton;
                    }
                    if vista == Vista::Esperando {
                        let (centro_espera, alto_espera, gap_ayuda) = if compacto {
                            (24., 36., 47.)
                        } else {
                            (26., 38., 51.)
                        };
                        let rect = Rect::from_center_size(
                            pt(y + centro_espera),
                            vec2(ancho.min(194.), alto_espera),
                        );
                        let b = control(ui, ui.id().with("cancel"), rect, cancelar);
                        if b.hovered() || b.has_focus() {
                            p.rect(
                                rect,
                                8.,
                                gray(25),
                                Stroke::new(1.5_f32, gray(if b.has_focus() { 210 } else { 84 })),
                            );
                        }
                        p.text(
                            rect.center(),
                            Align2::CENTER_CENTER,
                            t("Cancelar   ·   Esc", "Cancel   ·   Esc"),
                            FontId::proportional(14.),
                            gray(213),
                        );
                        if b.clicked() {
                            salida = Accion::Cancelar;
                        }
                        y = rotulo(
                            ui,
                            t("R o Intro para reabrir", "Press R or Enter to reopen"),
                            y + gap_ayuda,
                            FontId::proportional(12.5),
                            160,
                        );
                    }
                    if let Some(msg) = aviso.filter(|_| !error) {
                        y = rotulo(
                            ui,
                            msg.texto(idioma),
                            y + 11.,
                            FontId::proportional(13.5),
                            212,
                        );
                    }
                    let lock = (y + if compacto { 22. } else { 33. })
                        .max(logo_y + if compacto { 350. } else { 355. });
                    for lado in [-1., 1.] {
                        p.line_segment(
                            [
                                pt(lock) + vec2(lado * 24., 0.),
                                pt(lock) + vec2(lado * ancho.min(280.) * 0.47, 0.),
                            ],
                            Stroke::new(1_f32, gray(55)),
                        );
                    }
                    p.circle_stroke(pt(lock - 3.), 5., Stroke::new(1.5_f32, gray(150)));
                    p.rect(
                        Rect::from_center_size(pt(lock + 4.), vec2(12., 12.)),
                        2.,
                        gray(2),
                        Stroke::new(1.5_f32, gray(150)),
                    );
                    let etiqueta = format!(
                        "{}  ·  v{}",
                        t("Acceso con Discord", "Discord sign-in"),
                        env!("CARGO_PKG_VERSION")
                    );
                    let final_y = rotulo(
                        ui,
                        &etiqueta,
                        lock + if compacto { 16. } else { 21. },
                        FontId::proportional(if compacto { 13. } else { 14. }),
                        163,
                    );
                    ui.set_min_height(final_y - r.top() + if compacto { 10. } else { 22. });
                    if let Some(n) = notificacion.filter(|n| n.vigente()) {
                        let area = ui.max_rect();
                        let ancho = 340_f32.min((area.width() - 24.).max(220.));
                        let alto = 66_f32;
                        let pos = area.min + vec2((area.width() - ancho) / 2., 52.);
                        let toast = Rect::from_min_size(pos, vec2(ancho, alto));
                        let p = ui.painter().clone();
                        p.rect(
                            toast,
                            10.,
                            Color32::from_rgb(20, 34, 26),
                            Stroke::new(1_f32, Color32::from_rgb(84, 164, 112)),
                        );
                        p.rect_filled(toast.shrink(2.), 8., Color32::from_rgb(28, 48, 36));
                        let check = toast.left_center() + vec2(24., 0.);
                        p.circle_stroke(
                            check,
                            11.,
                            Stroke::new(2_f32, Color32::from_rgb(120, 220, 150)),
                        );
                        p.line_segment(
                            [check + vec2(-5., 0.), check + vec2(-1., 5.)],
                            Stroke::new(2_f32, Color32::from_rgb(120, 220, 150)),
                        );
                        p.line_segment(
                            [check + vec2(-1., 5.), check + vec2(6., -5.)],
                            Stroke::new(2_f32, Color32::from_rgb(120, 220, 150)),
                        );
                        p.text(
                            toast.left_center() + vec2(46., -7.),
                            Align2::LEFT_CENTER,
                            &n.titulo,
                            estilo::destacado(14.),
                            Color32::from_gray(242),
                        );
                        p.text(
                            toast.left_center() + vec2(46., 10.),
                            Align2::LEFT_CENTER,
                            &n.cuerpo,
                            FontId::proportional(12.5),
                            Color32::from_gray(204),
                        );
                        let cierre = toast.right_center() + vec2(-16., 0.);
                        let pulsacion = ctx.input(|i| i.pointer.any_click());
                        let posicion = ctx.input(|i| i.pointer.interact_pos());
                        let dentro = posicion.is_some_and(|pos| (pos - cierre).length() <= 12.);
                        if dentro && pulsacion {
                            salida = Accion::CerrarNotificacion;
                        }
                        p.text(
                            cierre,
                            Align2::CENTER_CENTER,
                            "×",
                            estilo::destacado(16.),
                            Color32::from_gray(220),
                        );
                    }
                });
        });
    salida
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn el_aviso_de_reinicio_solo_aparece_en_mooclient() {
        let ctx = Context::default();
        crate::estilo::instalar(&ctx);
        for (idioma, aviso) in [
            (Idioma::Es, "Reinicia Lunar"),
            (Idioma::En, "Restart Lunar"),
        ] {
            let salida = ctx.run(
                RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(420., 580.))),
                    ..Default::default()
                },
                |ctx| {
                    show(
                        ctx,
                        Vista::Miembro,
                        None,
                        Some("cuenta_de_prueba"),
                        idioma,
                        false,
                        None,
                        EstadoCliente::ActualizarPuente,
                    );
                },
            );
            let cajas = |texto: &str| {
                salida
                    .shapes
                    .iter()
                    .filter_map(|forma| match &forma.shape {
                        Shape::Text(t) if t.galley.job.text == texto => {
                            Some(t.galley.rect.translate(t.pos.to_vec2()))
                        }
                        _ => None,
                    })
                    .collect::<Vec<_>>()
            };
            let moo = cajas("MooClient")[0];
            let avisos = cajas(aviso);
            assert_eq!(avisos.len(), 1);
            assert!((moo.top()..=moo.bottom()).contains(&avisos[0].center().y));
            assert!(moo.right() < avisos[0].left());
        }
    }

    #[test]
    fn la_notificacion_slinky_se_dibuja_y_expira() {
        let ctx = Context::default();
        crate::estilo::instalar(&ctx);
        let activa = Notificacion::nueva(
            "Slinky cargado",
            "Notificaciones activas",
            Duration::from_secs(30),
        );
        let texto_de = |notificacion: &Notificacion| {
            let salida = ctx.run(
                RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(420., 580.))),
                    ..Default::default()
                },
                |ctx| {
                    let _ = show(
                        ctx,
                        Vista::Miembro,
                        None,
                        Some("cuenta_de_prueba"),
                        Idioma::En,
                        false,
                        Some(notificacion),
                        EstadoCliente::Elegir,
                    );
                },
            );
            salida
                .shapes
                .iter()
                .filter_map(|forma| match &forma.shape {
                    Shape::Text(t) => Some(t.galley.job.text.as_str()),
                    _ => None,
                })
                .collect::<Vec<_>>()
                .join("\n")
        };
        let texto_pintado = texto_de(&activa);
        assert!(texto_pintado.contains("Slinky cargado"));
        assert!(texto_pintado.contains("Notificaciones activas"));
        let expirada = Notificacion {
            titulo: "NO debería verse".into(),
            cuerpo: "NO".into(),
            expira: Instant::now() - Duration::from_secs(1),
        };
        assert!(!texto_de(&expirada).contains("NO debería verse"));
    }
    #[test]
    fn reintentar_y_apagar_son_controles_separados() {
        let ctx = Context::default();
        crate::estilo::instalar(&ctx);
        let frame = |events| {
            let mut accion = Accion::Nada;
            let salida = ctx.run(
                RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(420., 580.))),
                    events,
                    ..Default::default()
                },
                |ctx| {
                    accion = show(
                        ctx,
                        Vista::Miembro,
                        None,
                        Some("test"),
                        Idioma::Es,
                        false,
                        None,
                        EstadoCliente::ReintentarPerfil,
                    );
                },
            );
            (salida, accion)
        };
        let (salida, _) = frame(vec![]);
        for (texto, esperado) in [
            (
                "MooClient",
                Accion::ElegirModulo(crate::carga_dll::Modulo::MooClient),
            ),
            ("Reintentar", Accion::ReintentarPerfil),
        ] {
            let pos = salida
                .shapes
                .iter()
                .find_map(|forma| match &forma.shape {
                    Shape::Text(t) if t.galley.job.text == texto => {
                        Some(t.galley.rect.translate(t.pos.to_vec2()).center())
                    }
                    _ => None,
                })
                .unwrap();
            let button = |pressed| Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed,
                modifiers: Modifiers::NONE,
            };
            frame(vec![Event::PointerMoved(pos), button(true)]);
            assert_eq!(frame(vec![button(false)]).1, esperado);
        }
    }

    #[test]
    fn discord_click_fires_once() {
        let ctx = Context::default();
        crate::estilo::instalar(&ctx);
        let frame = |events| {
            let input = RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(420., 580.))),
                events,
                ..Default::default()
            };
            let mut clicked = false;
            let output = ctx.run(input, |ctx| {
                clicked = show(
                    ctx,
                    Vista::Iniciar,
                    None,
                    None,
                    Idioma::En,
                    false,
                    None,
                    EstadoCliente::Elegir,
                ) == Accion::Principal
            });
            assert!(!output.shapes.is_empty());
            clicked
        };
        let pos = pos2(210., 399.);
        let button = |pressed| Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        };
        assert!(!frame(vec![]));
        assert!(!frame(vec![Event::PointerMoved(pos), button(true)]));
        assert!(frame(vec![button(false)]));
        assert!(!frame(vec![]));
    }
}
