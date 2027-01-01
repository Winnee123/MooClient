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
mod session_lease;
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
    session_lease: Option<session_lease::SessionLease>,
    moo_selected_ms: Option<u64>,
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
        self.session_lease = None;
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
            Accion::ElegirModulo(carga_dll::Modulo::MooClient)
                if estado == Vista::Miembro && self.miembro =>
            {
                self.prueba_dll.detener();
                self.notificacion = None;
                if matches!(
                    self.estado_cliente,
                    login::EstadoCliente::Cargando(carga_dll::Modulo::MooClient)
                        | login::EstadoCliente::Cargado(carga_dll::Modulo::MooClient)
                ) {
                    self.session_lease = None;
                    self.hud = None;
                    self.moo_selected_ms = None;
                    self.estado_cliente = login::EstadoCliente::Elegir;
                } else {
                    self.moo_selected_ms = Some(lunar_agent::epoch_ms());
                    self.estado_cliente =
                        login::EstadoCliente::Cargando(carga_dll::Modulo::MooClient);
                    if !cfg!(test) {
                        match self.iniciar_moo() {
                            Ok(control) => match session_lease::SessionLease::start() {
                                Ok(lease) => {
                                    self.hud = Some(control);
                                    self.session_lease = Some(lease);
                                }
                                Err(error) => self.error_hud(format!(
                                    "No se pudo activar la sesión de MooClient: {error}"
                                )),
                            },
                            Err(error) => self.error_hud(error),
                        }
                    }
                }
            }
            Accion::ElegirModulo(modulo) if estado == Vista::Miembro && self.miembro => {
                self.session_lease = None;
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
        self.session_lease = None;
        self.estado_cliente = login::EstadoCliente::Elegir;
        self.moo_selected_ms = None;
        self.notificacion = Some(login::Notificacion::nueva(
            "MooClient".to_owned(),
            error,
            Duration::from_secs(10),
        ));
    }

    fn iniciar_moo(&mut self) -> Result<moo_core::Control, String> {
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
            self.notificacion = Some(login::Notificacion::nueva(
                "MooClient".to_owned(),
                error,
                Duration::from_secs(10),
            ));
        }
        Ok(control)
    }

    fn preparar_perfil_moo(&mut self) -> Result<(), String> {
        let jar = lunar_agent::extract_local_bundle()?;
        let setup = profile_setup::ProfileSetup::open_default()?;
        let profiles = setup.eligible_profiles()?;
        let profile_id = match profiles.as_slice() {
            [profile] => profile.id.clone(),
            [] => {
                return Err(
                    "Crea en Lunar un perfil estándar 1.8.9 sin Forge para MooClient.".to_owned(),
                )
            }
            _ => {
                return Err(
                    "Hay varios perfiles Lunar 1.8.9 sin Forge; selecciona uno para MooClient."
                        .to_owned(),
                )
            }
        };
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

impl eframe::App for Moo {
    fn update(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        let estado = self.estado();
        if let Some(hud) = &mut self.hud {
            ctx.request_repaint_after(Duration::from_millis(500));
            if let Some(resultado) = hud.resultado() {
                self.session_lease = None;
                self.hud = None;
                self.moo_selected_ms = None;
                self.estado_cliente = login::EstadoCliente::Elegir;
                if let Err(e) = resultado {
                    self.error_hud(e);
                }
            }
        }
        if let Some(selected_ms) = self.moo_selected_ms {
            let ready = lunar_agent::bundle_available()
                && lunar_agent::read_local_status()
                    .is_some_and(|status| {
                        status.ready_since(
                            selected_ms,
                            lunar_agent::epoch_ms(),
                            &minecraft::pids_del_juego(),
                        )
                    });
            self.estado_cliente = if ready {
                login::EstadoCliente::Cargado(carga_dll::Modulo::MooClient)
            } else {
                login::EstadoCliente::Cargando(carga_dll::Modulo::MooClient)
            };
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
