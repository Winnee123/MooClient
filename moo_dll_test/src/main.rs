#![windows_subsystem = "windows"]
use eframe::egui;
use login::{Accion, Vista};
use std::{
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver, TryRecvError},
        Arc,
    },
    thread,
    time::Duration,
};

mod acceso;
mod carga_dll;
mod estilo;
mod idioma;
use acceso::Fase;
use idioma::{Aviso, Idioma};
mod ids;
mod login;
mod lunar_agent;
mod minecraft;
mod profile_setup;
#[cfg(test)]
mod pruebas_vista;
mod sesion;

use sesion::Recuerdo;
type Resultado = Result<(sesion::Tokens, acceso::Identidad), acceso::Error>;

struct Intento {
    cancelar: Arc<AtomicBool>,
    resultado: Receiver<Resultado>,
    reabrir: Arc<AtomicBool>,
    fase: Option<Fase>,
    progreso: Receiver<Fase>,
}

impl Drop for Intento {
    fn drop(&mut self) {
        self.cancelar.store(true, Ordering::Release);
    }
}

#[derive(Default)]
struct Moo {
    intento: Option<Intento>,
    validacion: Option<Receiver<Resultado>>,
    miembro: bool,
    cuenta: Option<String>,
    recuerdo: Option<Recuerdo>,
    ayuda: bool,
    mensaje: Option<Aviso>,
    idioma: Idioma,
    movimiento: bool,
    prueba_dll: carga_dll::Prueba,
    hud: Option<moo_core::Control>,
    moo_selected_ms: Option<u64>,
    perfil_pendiente: bool,
    minecraft: minecraft::Apertura,
    notificacion: Option<login::Notificacion>,
    estado_cliente: login::EstadoCliente,
}

impl Moo {
    fn abrir(recuerdo: Option<Recuerdo>) -> Self {
        let mut moo = Self {
            recuerdo,
            ..Self::default()
        };
        if let Some(tokens) = moo.recuerdo.as_ref().and_then(Recuerdo::cargar) {
            moo.validar_sesion(tokens);
        }
        moo
    }

    fn validar_sesion(&mut self, mut tokens: sesion::Tokens) {
        if cfg!(test) {
            return;
        }
        let (tx, rx) = mpsc::channel();
        self.validacion = Some(rx);
        let hilo = thread::Builder::new()
            .name("moo-sesion".into())
            .spawn(move || {
                let cancelar = Arc::new(AtomicBool::new(false));
                let resultado = acceso::revalidar(&mut tokens, &cancelar, |_| {});
                let _ = tx.send(resultado.map(|identidad| (tokens, identidad)));
            });
        if hilo.is_err() {
            self.validacion = None;
        }
    }

    fn iniciar(&mut self, ctx: &egui::Context) {
        if self.intento.is_some() || self.miembro {
            return;
        }
        self.mensaje = None;
        let (tx, rx) = mpsc::channel();
        let cancelar = Arc::new(AtomicBool::new(false));
        let bandera = Arc::clone(&cancelar);
        let reabrir = Arc::new(AtomicBool::new(false));
        let solicitud = reabrir.clone();
        let (paso, progreso) = mpsc::channel();
        let ctx = ctx.clone();
        let hilo = thread::Builder::new()
            .name("discord".into())
            .spawn(move || {
                let respuesta = acceso::entrar(&bandera, &solicitud, |fase| {
                    if paso.send(fase).is_ok() {
                        ctx.request_repaint();
                    }
                });
                if tx.send(respuesta).is_ok() {
                    ctx.request_repaint();
                }
            });
        if hilo.is_err() {
            self.mensaje = Some(Aviso::Inicio);
        } else {
            self.intento = Some(Intento {
                cancelar,
                resultado: rx,
                reabrir,
                progreso,
                fase: None,
            });
        }
    }

    fn estado(&mut self) -> Vista {
        if let Some(recibido) = self.validacion.as_ref().map(Receiver::try_recv) {
            match recibido {
                Err(TryRecvError::Empty) => return Vista::Membresia,
                Err(TryRecvError::Disconnected) => {
                    self.validacion = None;
                    self.cuenta = None;
                    self.mensaje = Some(Aviso::Acceso(acceso::Error::Discord));
                }
                Ok(Ok((tokens, identidad))) => {
                    self.validacion = None;
                    self.miembro = true;
                    self.cuenta = Some(identidad.usuario);
                    let guardado = self
                        .recuerdo
                        .as_ref()
                        .is_some_and(|r| r.guardar(&tokens).is_ok());
                    self.mensaje = (!guardado).then_some(Aviso::Guardar);
                }
                Ok(Err(error)) => {
                    self.validacion = None;
                    self.cuenta = None;
                    if !matches!(error, acceso::Error::Tiempo | acceso::Error::Conexion) {
                        if let Some(recuerdo) = &self.recuerdo {
                            let _ = recuerdo.olvidar();
                        }
                    }
                    self.mensaje = Some(Aviso::Acceso(error));
                }
            }
        }
        if let Some(intento) = self.intento.as_mut() {
            for fase in intento.progreso.try_iter() {
                intento.fase = Some(fase);
            }
            let r = match intento.resultado.try_recv() {
                Err(TryRecvError::Empty) => {
                    return match intento.fase {
                        None => Vista::Abriendo,
                        Some(Fase::Navegador) => Vista::Esperando,
                        Some(Fase::Cuenta) => Vista::Cuenta,
                        Some(Fase::Membresia) => Vista::Membresia,
                    }
                }
                Err(TryRecvError::Disconnected) => Err(acceso::Error::Discord),
                Ok(r) => r,
            };
            self.intento = None;
            match r {
                Ok((tokens, identidad)) => {
                    self.miembro = true;
                    self.cuenta = Some(identidad.usuario);
                    let guardado = self
                        .recuerdo
                        .as_ref()
                        .is_some_and(|r| r.guardar(&tokens).is_ok());
                    self.mensaje = (!guardado).then_some(Aviso::Guardar);
                }
                Err(e) => {
                    self.cuenta = None;
                    self.mensaje = Some(Aviso::Acceso(e));
                }
            }
        }
        if self.miembro {
            Vista::Miembro
        } else if self.ayuda {
            Vista::Ayuda
        } else {
            Vista::Iniciar
        }
    }

    fn cancelar_o_salir(&mut self) {
        if self.miembro && self.recuerdo.as_ref().is_some_and(|r| r.olvidar().is_err()) {
            self.mensaje = Some(Aviso::Borrar);
            return;
        }
        self.prueba_dll.detener();
        self.hud = None;
        self.moo_selected_ms = None;
        self.miembro = false;
        self.cuenta = None;
        self.intento = None;
        self.validacion = None;
        self.mensaje = None;
        self.ayuda = false;
        self.notificacion = None;
        self.estado_cliente = login::EstadoCliente::Elegir;
    }

    fn actuar(&mut self, ctx: &egui::Context, estado: Vista, accion: Accion) {
        match accion {
            Accion::Nada => return,
            Accion::Idioma => {
                self.idioma = self.idioma.otro();
                if self.idioma.guardar().is_err() && self.mensaje.is_none() {
                    self.mensaje = Some(Aviso::Idioma);
                }
            }
            Accion::Ayuda if matches!(estado, Vista::Iniciar | Vista::Ayuda) => {
                self.ayuda = !self.ayuda;
                self.mensaje = None;
            }
            Accion::Cancelar if estado.en_curso() || estado == Vista::Ayuda => {
                self.cancelar_o_salir()
            }
            Accion::Principal => match estado {
                Vista::Iniciar => self.iniciar(ctx),
                Vista::Esperando => {
                    if let Some(i) = self
                        .intento
                        .as_ref()
                        .filter(|i| i.fase == Some(Fase::Navegador))
                    {
                        i.reabrir.store(true, Ordering::Release);
                    }
                }
                Vista::Abriendo | Vista::Cuenta | Vista::Membresia => self.cancelar_o_salir(),
                Vista::Ayuda => {
                    ctx.copy_text(acceso::RETORNO.to_owned());
                    self.mensaje = Some(Aviso::Copiado);
                }
                Vista::Miembro => {}
            },
            Accion::ReintentarPerfil
                if estado == Vista::Miembro
                    && self.miembro
                    && self.moo_selected_ms.is_some()
                    && self.estado_cliente == login::EstadoCliente::ReintentarPerfil =>
            {
                // Keep the HUD and its controls alive when retrying a blocked setup.
                self.notificacion = None;
                self.moo_selected_ms = Some(lunar_agent::epoch_ms());
                self.estado_cliente = login::EstadoCliente::Cargando(carga_dll::Modulo::MooClient);
                self.perfil_pendiente = false;
                if !cfg!(test) && minecraft::pids_del_juego().is_empty() {
                    if let Err(error) = self.preparar_perfil_moo() {
                        self.aviso_perfil(error);
                    }
                }
            }
            Accion::ElegirModulo(carga_dll::Modulo::MooClient)
                if estado == Vista::Miembro && self.miembro =>
            {
                self.prueba_dll.detener();
                self.notificacion = None;
                self.perfil_pendiente = false;
                if self.moo_selected_ms.is_some() {
                    self.hud = None;
                    self.moo_selected_ms = None;
                    self.estado_cliente = login::EstadoCliente::Elegir;
                } else {
                    self.moo_selected_ms = Some(lunar_agent::epoch_ms());
                    self.estado_cliente =
                        login::EstadoCliente::Cargando(carga_dll::Modulo::MooClient);
                    if !cfg!(test) {
                        match self.iniciar_moo() {
                            Ok(control) => self.hud = Some(control),
                            Err(error) => self.error_hud(error),
                        }
                    }
                }
            }
            Accion::ElegirModulo(modulo) if estado == Vista::Miembro && self.miembro => {
                self.hud = None;
                self.moo_selected_ms = None;
                self.estado_cliente = login::EstadoCliente::Cargando(modulo);
                self.minecraft.actualizar(true);
                self.prueba_dll.iniciar(modulo);
            }
            Accion::CerrarSesion if estado == Vista::Miembro => self.cancelar_o_salir(),
            Accion::CerrarNotificacion => self.notificacion = None,
            _ => return,
        }
        ctx.request_repaint();
    }

    fn error_hud(&mut self, error: String) {
        self.estado_cliente = login::EstadoCliente::Elegir;
        self.moo_selected_ms = None;
        self.notificacion = Some(login::Notificacion::nueva(
            "MooClient".to_owned(),
            error,
            Duration::from_secs(10),
        ));
    }

    fn iniciar_moo(&mut self) -> Result<moo_core::Control, String> {
        moo_core::preparar_configuracion()
            .map_err(|e| format!("No se pudo desactivar la configuración antigua: {e}"))?;
        // The HUD is usable during an existing game. Profile writes are only
        // for the next JVM startup and must not block the overlay mid-game.
        let game_running = !minecraft::pids_del_juego().is_empty();
        let (control, setup_error) = iniciar_hud_moo(
            game_running,
            || {
                moo_core::Control::iniciar(minecraft::es_ventana_del_juego)
                    .map_err(|error| error.to_string())
            },
            || self.preparar_perfil_moo(),
        )?;
        if let Some(error) = setup_error {
            self.aviso_perfil(error);
        }
        Ok(control)
    }

    fn aviso_perfil(&mut self, error: String) {
        self.perfil_pendiente = true;
        self.notificacion = Some(login::Notificacion::nueva(
            "MooClient".to_owned(),
            error,
            Duration::from_secs(12),
        ));
    }

    fn preparar_perfil_moo(&mut self) -> Result<(), String> {
        let jar = lunar_agent::extract_local_bundle()?;
        let setup = profile_setup::ProfileSetup::open_default()?;
        let profile_id = setup.selected_standard_profile()?;
        setup.install(&profile_id, &jar)?;
        self.minecraft.abrir_perfil_lunar(&profile_id)?;
        Ok(())
    }
}

/// Keep the local HUD alive even if Lunar profile setup fails. A running game
/// already has its JVM arguments fixed, so profile installation waits until
/// its next launch.
fn iniciar_hud_moo<T>(
    game_running: bool,
    start_hud: impl FnOnce() -> Result<T, String>,
    prepare_profile: impl FnOnce() -> Result<(), String>,
) -> Result<(T, Option<String>), String> {
    let hud = start_hud()?;
    let setup_error = if game_running {
        None
    } else {
        prepare_profile().err()
    };
    Ok((hud, setup_error))
}

fn estado_puente(
    status: Option<lunar_agent::BridgeStatus>,
    pids: &[u32],
    selected_ms: u64,
    now: u64,
    pending_profile: bool,
    bundled: bool,
) -> login::EstadoCliente {
    use carga_dll::Modulo::MooClient;
    use login::EstadoCliente::*;
    use lunar_agent::BridgeState;
    if pids.is_empty() {
        return if pending_profile {
            ReintentarPerfil
        } else {
            Cargando(MooClient)
        };
    }
    let Some(s) = status.filter(|s| s.fresh_for_game(now, pids)) else {
        return if now.saturating_sub(selected_ms) > 12_000 {
            SinPuente
        } else {
            Cargando(MooClient)
        };
    };
    if s.state == BridgeState::Stopped {
        return SinPuente;
    }
    if s.outdated(now, pids) || s.protocol > moo_core::BRIDGE_PROTOCOL {
        return ActualizarPuente;
    }
    match s.state {
        BridgeState::WaitingWorld => EntrarMundo,
        BridgeState::ErrorMappingOrSchedule | BridgeState::ErrorTick => ErrorPuente,
        _ if bundled && s.ready_since(selected_ms, now, pids) => {
            match moo_core::HudProtocol::for_version(s.protocol) {
                moo_core::HudProtocol::Basic => PuenteBasico,
                moo_core::HudProtocol::Detailed => PuenteAnterior,
                moo_core::HudProtocol::WithPreferences => Cargado(MooClient),
                moo_core::HudProtocol::Unsupported => ActualizarPuente,
            }
        }
        _ => Cargando(MooClient),
    }
}

impl eframe::App for Moo {
    fn update(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        let estado = self.estado();
        if let Some(hud) = &mut self.hud {
            ctx.request_repaint_after(Duration::from_millis(500));
            if let Some(resultado) = hud.resultado() {
                self.hud = None;
                self.moo_selected_ms = None;
                self.estado_cliente = login::EstadoCliente::Elegir;
                if let Err(e) = resultado {
                    self.error_hud(e);
                }
            }
        }
        if let Some(selected_ms) = self.moo_selected_ms {
            let pids = minecraft::pids_del_juego();
            let now = lunar_agent::epoch_ms();
            let status = lunar_agent::read_local_status();
            let next = estado_puente(
                status,
                &pids,
                selected_ms,
                now,
                self.perfil_pendiente,
                lunar_agent::bundle_available(),
            );
            if matches!(
                next,
                login::EstadoCliente::PuenteBasico
                    | login::EstadoCliente::PuenteAnterior
                    | login::EstadoCliente::ActualizarPuente
                    | login::EstadoCliente::SinPuente
                    | login::EstadoCliente::ErrorPuente
            ) {
                // If this game closes, offer a retry without launching anything automatically.
                self.perfil_pendiente = true;
            } else if next == login::EstadoCliente::Cargado(carga_dll::Modulo::MooClient) {
                self.perfil_pendiente = false;
            }
            if self.estado_cliente != next {
                let hint = match next {
                    login::EstadoCliente::PuenteAnterior => Some("HUD activo. Para aplicar los nuevos ajustes, cierra Lunar y su launcher y pulsa Reintentar."),
                    login::EstadoCliente::ActualizarPuente => Some("Puente incompatible. Cierra el juego y Lunar desde la bandeja y pulsa Reintentar."),
                    login::EstadoCliente::SinPuente => Some("El juego no envía datos. Cierra Lunar y su launcher y pulsa Reintentar."),
                    login::EstadoCliente::ErrorPuente => Some("El puente informó de un error. Cierra Lunar y su launcher y pulsa Reintentar."),
                    login::EstadoCliente::PuenteBasico => Some("Player ESP y los marcadores básicos están disponibles. Para los ajustes completos, cierra Lunar y pulsa Reintentar."),
                    _ => None,
                };
                if let Some(hint) = hint {
                    self.notificacion = Some(login::Notificacion::nueva(
                        "MooClient",
                        hint,
                        Duration::from_secs(10),
                    ));
                } else if matches!(
                    next,
                    login::EstadoCliente::Cargado(_)
                        | login::EstadoCliente::EntrarMundo
                        | login::EstadoCliente::ReintentarPerfil
                ) && self.estado_cliente
                    != login::EstadoCliente::Cargando(carga_dll::Modulo::MooClient)
                {
                    self.notificacion = None;
                }
            }
            self.estado_cliente = next;
            ctx.request_repaint_after(Duration::from_secs(1));
        }
        if self.miembro {
            if let Some((modulo, resultado)) = self.prueba_dll.tomar_resultado() {
                self.estado_cliente = match &resultado {
                    carga_dll::ResultadoInyeccion::Ok { .. } => {
                        login::EstadoCliente::Cargado(modulo)
                    }
                    carga_dll::ResultadoInyeccion::Fallo { .. } => login::EstadoCliente::Elegir,
                };
                self.notificacion = notificacion_de(modulo, resultado, self.idioma);
            }
        }
        if self.notificacion.as_ref().is_some_and(|n| !n.vigente()) {
            self.notificacion = None;
        }
        if estado.en_curso() {
            ctx.request_repaint_after(Duration::from_millis(250));
        }
        let accion = login::show(
            ctx,
            estado,
            self.mensaje.as_ref(),
            self.cuenta.as_deref(),
            self.idioma,
            self.movimiento,
            self.notificacion.as_ref(),
            self.estado_cliente,
        );
        self.actuar(ctx, estado, accion);
    }
}

fn notificacion_de(
    modulo: carga_dll::Modulo,
    resultado: carga_dll::ResultadoInyeccion,
    idioma: Idioma,
) -> Option<login::Notificacion> {
    let (titulo, cuerpo) = match resultado {
        // La bienvenida se muestra como aviso superpuesto sobre el juego; en
        // el cliente no hace falta duplicarla.
        carga_dll::ResultadoInyeccion::Ok { .. } => return None,
        carga_dll::ResultadoInyeccion::Fallo { .. } => (
            if idioma == Idioma::Es {
                format!("No se pudo cargar {}", modulo.etiqueta())
            } else {
                format!("Could not load {}", modulo.etiqueta())
            },
            if idioma == Idioma::Es {
                "Revisa moo-inyeccion.log para el detalle."
            } else {
                "Check moo-inyeccion.log for details."
            },
        ),
    };
    Some(login::Notificacion::nueva(
        titulo,
        cuerpo,
        Duration::from_secs(12),
    ))
}

fn icono() -> egui::IconData {
    eframe::icon_data::from_png_bytes(include_bytes!("../assets/icon.png"))
        .expect("El icono integrado de Moo Client debe ser un PNG válido")
}

fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_icon(icono())
            .with_inner_size([420., 580.])
            .with_decorations(false)
            .with_resizable(false),
        centered: true,
        ..Default::default()
    };
    eframe::run_native(
        "Moo Client",
        options,
        Box::new(|cc| {
            estilo::instalar(&cc.egui_ctx);
            let mut moo = Moo::abrir(Recuerdo::local());
            moo.idioma = Idioma::leer();
            moo.movimiento = estilo::permite_movimiento();
            Ok(Box::new(moo))
        }),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    #[test]
    fn el_estado_distingue_perfil_bloqueado_mundo_y_puente_basico() {
        use carga_dll::Modulo::MooClient;
        use login::EstadoCliente::*;
        let estado = |protocol, state| {
            lunar_agent::BridgeStatus::parse(&format!(
            "protocol={protocol}\nstate={state}\nmovement=3\nmodules=536641533\npid=9660\nupdated_ms=12500\nworld_ticks=146\naim_applied=0\njump_applied=0\n"))
        };
        let comprobar = |v, s| estado_puente(estado(v, s), &[9660], 200, 12600, false, true);
        assert_eq!(comprobar(5, "ready"), PuenteBasico);
        assert_eq!(comprobar(5, "paused"), PuenteBasico);
        assert_eq!(comprobar(5, "stopped"), SinPuente);
        assert_eq!(comprobar(6, "waiting_world"), EntrarMundo);
        assert_eq!(comprobar(6, "ready"), PuenteAnterior);
        assert_eq!(comprobar(6, "paused"), PuenteAnterior);
        assert_eq!(comprobar(7, "ready"), Cargado(MooClient));
        assert_eq!(comprobar(6, "error_tick"), ErrorPuente);
        assert_eq!(comprobar(6, "error_mapping_or_schedule"), ErrorPuente);
        assert_eq!(comprobar(4, "ready"), ActualizarPuente);
        assert_eq!(
            estado_puente(estado(6, "ready"), &[1], 200, 12600, false, true),
            SinPuente
        );
        assert_eq!(
            estado_puente(None, &[], 200, 12600, true, true),
            ReintentarPerfil
        );
        assert_eq!(
            estado_puente(None, &[], 200, 12600, false, true),
            Cargando(MooClient)
        );
        assert_eq!(
            estado_puente(estado(7, "ready"), &[9660], 200, 12600, true, true),
            Cargado(MooClient)
        );
    }
    #[test]
    fn reintentar_el_perfil_no_apaga_el_hud_y_solo_funciona_si_esta_pendiente() {
        let mut m = Moo {
            miembro: true,
            moo_selected_ms: Some(1),
            perfil_pendiente: true,
            estado_cliente: login::EstadoCliente::ReintentarPerfil,
            ..Default::default()
        };
        let ctx = egui::Context::default();
        m.actuar(&ctx, Vista::Miembro, Accion::ReintentarPerfil);
        assert!(m.moo_selected_ms.is_some());
        assert!(!m.perfil_pendiente);
        assert_eq!(
            m.estado_cliente,
            login::EstadoCliente::Cargando(carga_dll::Modulo::MooClient)
        );
        m.actuar(
            &ctx,
            Vista::Miembro,
            Accion::ElegirModulo(carga_dll::Modulo::MooClient),
        );
        assert!(m.moo_selected_ms.is_none());
        m.actuar(&ctx, Vista::Miembro, Accion::ReintentarPerfil);
        assert!(m.moo_selected_ms.is_none());
    }

    #[test]
    fn hud_de_partida_activa_no_intenta_cambiar_el_perfil() {
        let (hud, setup_error) = iniciar_hud_moo(
            true,
            || Ok(42),
            || panic!("no se debe cambiar el perfil mientras la partida está abierta"),
        )
        .unwrap();
        assert_eq!(hud, 42);
        assert_eq!(setup_error, None);
    }

    #[test]
    fn fallo_al_preparar_lunar_no_cierra_el_hud() {
        let hud_started = Cell::new(false);
        let (hud, setup_error) = iniciar_hud_moo(
            false,
            || {
                hud_started.set(true);
                Ok(42)
            },
            || {
                assert!(hud_started.get(), "el HUD debe iniciarse antes del perfil");
                Err("Lunar está abierto".to_owned())
            },
        )
        .unwrap();
        assert_eq!(hud, 42);
        assert_eq!(setup_error.as_deref(), Some("Lunar está abierto"));
    }

    #[test]
    fn icono_de_la_ventana() {
        let icono = icono();
        assert_eq!((icono.width, icono.height), (256, 256));
        assert_eq!(icono.rgba.len(), 256 * 256 * 4);
        assert!(icono.rgba.as_chunks::<4>().0.iter().any(|p| p[3] == 0));
        assert!(icono.rgba.as_chunks::<4>().0.iter().any(|p| p[3] == 255));
    }
    fn ficticio() -> (Moo, mpsc::Sender<Resultado>) {
        let (tx, rx) = mpsc::channel();
        let intento = Intento {
            cancelar: Arc::new(AtomicBool::new(false)),
            resultado: rx,
            reabrir: Arc::new(AtomicBool::new(false)),
            fase: Some(Fase::Navegador),
            progreso: mpsc::channel().1,
        };
        (
            Moo {
                intento: Some(intento),
                ..Default::default()
            },
            tx,
        )
    }
    #[test]
    fn reapertura_y_avance_solo_durante_la_espera() {
        let (mut m, _tx) = ficticio();
        let (fase, rx) = mpsc::channel();
        m.intento.as_mut().unwrap().progreso = rx;
        let c = egui::Context::default();
        let reabrir = m.intento.as_ref().unwrap().reabrir.clone();
        assert_eq!(m.estado(), Vista::Esperando);
        m.actuar(&c, Vista::Esperando, Accion::Principal);
        assert!(reabrir.swap(false, Ordering::AcqRel));
        fase.send(Fase::Cuenta).unwrap();
        assert_eq!(m.estado(), Vista::Cuenta);
        m.actuar(&c, Vista::Esperando, Accion::Principal);
        assert!(!reabrir.load(Ordering::Acquire));
        fase.send(Fase::Membresia).unwrap();
        assert_eq!(m.estado(), Vista::Membresia);
        m.actuar(&c, Vista::Membresia, Accion::Cancelar);
        assert_eq!(m.estado(), Vista::Iniciar);
    }
    fn tokens() -> sesion::Tokens {
        sesion::Tokens {
            acceso: "acceso-de-prueba".into(),
            refresco: "refresco-de-prueba".into(),
            expira: 1_900_000_000,
        }
    }
    fn identidad() -> acceso::Identidad {
        acceso::Identidad {
            id: "333333333333333333".into(),
            usuario: "cuenta-de-prueba".into(),
        }
    }
    #[test]
    fn la_sesion_guardada_se_revalida_antes_de_conceder_acceso() {
        let entorno = tempfile::tempdir().unwrap();
        let memoria = || Some(Recuerdo::en(entorno.path()));
        let (mut m, tx) = ficticio();
        m.recuerdo = memoria();
        assert_eq!(m.estado(), Vista::Esperando);
        tx.send(Ok((tokens(), identidad()))).unwrap();
        assert_eq!(m.estado(), Vista::Miembro);
        assert_eq!(m.cuenta.as_deref(), Some("cuenta-de-prueba"));
        assert!(m.mensaje.is_none());
        assert_eq!(memoria().unwrap().cargar(), Some(tokens()));
        drop(m);

        let mut reabierto = Moo::abrir(memoria());
        assert!(!reabierto.miembro);
        let (tx, rx) = mpsc::channel();
        reabierto.validacion = Some(rx);
        assert_eq!(reabierto.estado(), Vista::Membresia);
        tx.send(Ok((tokens(), identidad()))).unwrap();
        assert_eq!(reabierto.estado(), Vista::Miembro);
        assert_eq!(reabierto.cuenta.as_deref(), Some("cuenta-de-prueba"));
        assert!(reabierto.mensaje.is_none());
        reabierto.cancelar_o_salir();
        assert_eq!(reabierto.estado(), Vista::Iniciar);
        assert!(reabierto.cuenta.is_none());
        assert_eq!(Moo::abrir(memoria()).estado(), Vista::Iniciar);
    }
    #[test]
    fn la_revalidacion_sin_membresia_deniega_y_borra_la_sesion() {
        let entorno = tempfile::tempdir().unwrap();
        let recuerdo = Recuerdo::en(entorno.path());
        recuerdo.guardar(&tokens()).unwrap();
        let mut m = Moo::abrir(Some(recuerdo));
        let (tx, rx) = mpsc::channel();
        m.validacion = Some(rx);
        assert_eq!(m.estado(), Vista::Membresia);
        tx.send(Err(acceso::Error::NoMiembro)).unwrap();
        assert_eq!(m.estado(), Vista::Iniciar);
        assert!(!m.miembro);
        assert!(m.cuenta.is_none());
        assert!(matches!(
            m.mensaje.as_ref(),
            Some(Aviso::Acceso(acceso::Error::NoMiembro))
        ));
        assert!(Recuerdo::en(entorno.path()).cargar().is_none());
    }
    #[test]
    fn error_de_red_al_revalidar_no_inyecta_ni_borra_la_sesion() {
        let entorno = tempfile::tempdir().unwrap();
        let recuerdo = Recuerdo::en(entorno.path());
        recuerdo.guardar(&tokens()).unwrap();
        let mut m = Moo::abrir(Some(recuerdo));
        let (tx, rx) = mpsc::channel();
        m.validacion = Some(rx);
        tx.send(Err(acceso::Error::Conexion)).unwrap();
        assert_eq!(m.estado(), Vista::Iniciar);
        assert!(!m.miembro);
        assert_eq!(Recuerdo::en(entorno.path()).cargar(), Some(tokens()));
    }
    #[test]
    fn cerrar_rechazar_y_cancelar() {
        let entorno = tempfile::tempdir().unwrap();
        let memoria = || Some(Recuerdo::en(entorno.path()));
        let (mut m, tx) = ficticio();
        m.recuerdo = memoria();
        tx.send(Err(acceso::Error::NoMiembro)).unwrap();
        assert_eq!(m.estado(), Vista::Iniciar);
        assert_eq!(Moo::abrir(memoria()).estado(), Vista::Iniciar);
        let (mut m, tx) = ficticio();
        m.recuerdo = memoria();
        m.cancelar_o_salir();
        assert!(tx.send(Ok((tokens(), identidad()))).is_err());
        assert_eq!(m.estado(), Vista::Iniciar);
        assert_eq!(Moo::abrir(memoria()).estado(), Vista::Iniciar);
        let (mut m, tx) = ficticio();
        tx.send(Ok((tokens(), identidad()))).unwrap();
        assert_eq!(m.estado(), Vista::Miembro);
        assert!(m.mensaje.is_some());
        m.cancelar_o_salir();
        assert_eq!(m.estado(), Vista::Iniciar);
    }
    #[test]
    fn la_carga_correcta_no_muestra_aviso_en_el_cliente_y_la_falla_si() {
        for modulo in [carga_dll::Modulo::Slinky, carga_dll::Modulo::MooClient] {
            assert!(notificacion_de(
                modulo,
                carga_dll::ResultadoInyeccion::Ok { pid: 1 },
                Idioma::Es
            )
            .is_none());
            assert!(notificacion_de(
                modulo,
                carga_dll::ResultadoInyeccion::Ok { pid: 1 },
                Idioma::En
            )
            .is_none());
        }
        let fallo = notificacion_de(
            carga_dll::Modulo::Slinky,
            carga_dll::ResultadoInyeccion::Fallo {
                mensaje: "x".into(),
                fatal: true,
            },
            Idioma::Es,
        )
        .expect("la falla debe avisarse en el cliente");
        assert_eq!(fallo.titulo(), "No se pudo cargar Slinky");
        assert!(fallo.cuerpo().contains("moo-inyeccion.log"));
        let fallo_en = notificacion_de(
            carga_dll::Modulo::Slinky,
            carga_dll::ResultadoInyeccion::Fallo {
                mensaje: "x".into(),
                fatal: true,
            },
            Idioma::En,
        )
        .expect("failure should be reported in the client");
        assert_eq!(fallo_en.titulo(), "Could not load Slinky");
        let fallo_moo = notificacion_de(
            carga_dll::Modulo::MooClient,
            carga_dll::ResultadoInyeccion::Fallo {
                mensaje: "x".into(),
                fatal: false,
            },
            Idioma::Es,
        )
        .expect("la falla de MooClient debe avisarse en el cliente");
        assert_eq!(fallo_moo.titulo(), "No se pudo cargar MooClient");
    }

    #[test]
    fn las_opciones_solo_cargan_modulos_con_membresia_verificada() {
        let (mut m, tx) = ficticio();
        let ctx = egui::Context::default();
        // Sin membresía verificada, elegir un módulo no hace nada.
        assert_eq!(m.estado(), Vista::Esperando);
        m.actuar(
            &ctx,
            Vista::Esperando,
            Accion::ElegirModulo(carga_dll::Modulo::Slinky),
        );
        assert!(!m.prueba_dll.activa());
        assert_eq!(m.estado_cliente, login::EstadoCliente::Elegir);

        tx.send(Ok((tokens(), identidad()))).unwrap();
        assert_eq!(m.estado(), Vista::Miembro);
        assert_eq!(m.estado_cliente, login::EstadoCliente::Elegir);
        assert!(!m.prueba_dll.activa());

        m.actuar(
            &ctx,
            Vista::Miembro,
            Accion::ElegirModulo(carga_dll::Modulo::Slinky),
        );
        assert!(m.prueba_dll.activa());
        assert_eq!(
            m.estado_cliente,
            login::EstadoCliente::Cargando(carga_dll::Modulo::Slinky)
        );

        // Cambiar al HUD local cancela cualquier carga anterior.
        m.actuar(
            &ctx,
            Vista::Miembro,
            Accion::ElegirModulo(carga_dll::Modulo::MooClient),
        );
        assert!(!m.prueba_dll.activa());
        assert_eq!(
            m.estado_cliente,
            login::EstadoCliente::Cargando(carga_dll::Modulo::MooClient)
        );
        m.actuar(
            &ctx,
            Vista::Miembro,
            Accion::ElegirModulo(carga_dll::Modulo::MooClient),
        );
        assert_eq!(m.estado_cliente, login::EstadoCliente::Elegir);
        m.actuar(
            &ctx,
            Vista::Miembro,
            Accion::ElegirModulo(carga_dll::Modulo::MooClient),
        );

        // Cerrar sesión detiene la carga y vuelve al inicio.
        m.actuar(&ctx, Vista::Miembro, Accion::CerrarSesion);
        assert_eq!(m.estado(), Vista::Iniciar);
        assert!(!m.prueba_dll.activa());
        assert_eq!(m.estado_cliente, login::EstadoCliente::Elegir);
    }
}
