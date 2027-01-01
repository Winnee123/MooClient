//! Editor y controles locales del HUD de MooClient.
pub mod aim_assist;
mod auto_clicker;
mod bridge;
pub use bridge::{HudProtocol, BRIDGE_PROTOCOL};
pub mod config;
mod cow;
mod diagnostico_auto_clicker;
mod estado;
mod grafico;
mod hud;
mod imgui_renderer;
pub mod jump_reset;
mod modules;
mod panel;
mod perfiles;
mod pintar_panel;
mod slinky;
mod ventana;
pub mod visible;
mod visuales;

use auto_clicker::{emitir_clic, AutoClicker, TipoClic};
use config::{ActivacionAutoClicker, Config};
use diagnostico_auto_clicker::{DiagnosticoAutoClicker, EstadoEntrada};
use estado::{
    cambiar_menu, clic_abajo, clic_derecho as alternar_detalles, movimiento, rueda, soltar,
    volver_al_panel, Estado,
};
use grafico::{rgb, tema, Caja};
use modules::MODULOS;
use panel::Hover;
use std::{
    collections::VecDeque,
    fs, io,
    os::windows::fs::OpenOptionsExt,
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    },
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};
use windows_sys::Win32::{
    Graphics::Gdi::{CreateSolidBrush, DeleteObject, FillRect, SetBkMode, HDC, TRANSPARENT},
    UI::{
        Input::KeyboardAndMouse::{
            GetAsyncKeyState, VK_A, VK_D, VK_LBUTTON, VK_RBUTTON, VK_S, VK_SPACE, VK_W,
        },
        WindowsAndMessaging::{
            GetCursorInfo, GetForegroundWindow, GetWindowThreadProcessId, CURSORINFO,
            CURSOR_SHOWING,
        },
    },
};

/// Un único panel por sesión del launcher. Se cierra también al salir de la cuenta.
pub struct Control {
    fin: Arc<AtomicBool>,
    hilo: Option<JoinHandle<Result<(), String>>>,
}

impl Control {
    pub fn iniciar(es_juego: fn(&str) -> bool) -> io::Result<Self> {
        let bloqueo = reservar_hud(&carpeta())?;
        let fin = Arc::new(AtomicBool::new(false));
        let bandera = fin.clone();
        let hilo = thread::Builder::new()
            .name("moo-hud".into())
            .spawn(move || {
                let _bloqueo = bloqueo;
                ventana::ejecutar(bandera, es_juego)
            })?;
        Ok(Self {
            fin,
            hilo: Some(hilo),
        })
    }

    pub fn resultado(&mut self) -> Option<Result<(), String>> {
        if !self.hilo.as_ref()?.is_finished() {
            return None;
        }
        Some(
            self.hilo
                .take()?
                .join()
                .unwrap_or_else(|_| Err("hud error".into())),
        )
    }
}

impl Drop for Control {
    fn drop(&mut self) {
        self.fin.store(true, Ordering::Release);
        if let Some(hilo) = self.hilo.take() {
            let _ = hilo.join();
        }
    }
}

// Impide que dos ventanas emitan clics o renueven permisos a la vez.
// Windows libera el identificador incluso tras un cierre forzado.
fn reservar_hud(dir: &Path) -> io::Result<fs::File> {
    fs::create_dir_all(dir)?;
    fs::OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(false)
        .share_mode(0)
        .open(dir.join("hud.lock"))
        .map_err(|e| match e.raw_os_error() {
            Some(32) => io::Error::new(
                io::ErrorKind::AlreadyExists,
                "Ya hay un HUD de MooClient abierto.",
            ),
            _ => e,
        })
}

#[cfg(test)]
fn carpeta() -> PathBuf {
    // The test runner must not take the desktop HUD lock or load live preferences.
    std::env::temp_dir().join(format!("moo-core-test-{}", std::process::id()))
}

#[cfg(not(test))]
fn carpeta() -> PathBuf {
    std::env::var_os("APPDATA")
        .or_else(|| std::env::var_os("LOCALAPPDATA"))
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir)
        .join("MooClient")
}

fn escribir_archivo(ruta: &Path, datos: &str) -> io::Result<()> {
    if let Some(dir) = ruta.parent() {
        fs::create_dir_all(dir)?;
    }
    let tmp = ruta.with_extension(format!("{}.tmp", std::process::id()));
    fs::write(&tmp, datos)?;
    // En Windows puede coincidir la lectura breve del agente con el reemplazo.
    // Solo se reintenta el cambio de nombre, sin abrir ni truncar el destino.
    for espera in [1, 2, 4, 8] {
        match fs::rename(&tmp, ruta) {
            Err(e) if matches!(e.raw_os_error(), Some(5 | 32 | 33)) => {
                thread::sleep(Duration::from_millis(espera));
            }
            resultado => return resultado,
        }
    }
    fs::rename(tmp, ruta)
}

// Los primeros agentes interpretaban estos ajustes persistentes como órdenes.
// Al migrar conserva incluso las claves que esta versión del HUD no conoce.
fn desarmar_config_anterior(ruta: &Path) -> io::Result<()> {
    let texto = match fs::read_to_string(ruta) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(()),
        resultado => resultado?,
    };
    let Ok(mut json) =
        serde_json::from_str::<serde_json::Value>(texto.trim_start_matches('\u{feff}'))
    else {
        return Ok(());
    };
    let mut cambio = false;
    for id in MODULOS_DE_SESION
        .into_iter()
        .chain(modules::EXTENSIONES.iter().copied())
    {
        let clave = format!("mod_{id}");
        if json.get(&clave).and_then(|v| v.as_bool()) == Some(true) {
            json[clave] = false.into();
            cambio = true;
        }
    }
    if cambio {
        escribir_archivo(ruta, &serde_json::to_string_pretty(&json)?)?;
    }
    Ok(())
}

pub fn preparar_configuracion() -> io::Result<()> {
    desarmar_config_anterior(&carpeta().join("config.json"))
}

const MODULOS_DE_SESION: [&str; 5] = [
    "aim_assist",
    "jump_reset",
    "auto_clicker",
    "sprint",
    "no_jump_delay",
];

fn desarmar_modulos(cfg: &mut Config) {
    for id in MODULOS_DE_SESION
        .into_iter()
        .chain(modules::EXTENSIONES.iter().copied())
    {
        if let Some(i) = modules::indice_por_id(id) {
            cfg.modulos[i] = false;
        }
    }
}

#[derive(Default)]
struct Pulsaciones {
    botones: [VecDeque<Instant>; 2],
}
impl Pulsaciones {
    fn contar(&mut self, ahora: Instant, antes: u8, nuevas: u8) -> bool {
        let mut cambio = false;
        for (i, lista) in self.botones.iter_mut().enumerate() {
            let bit = 1 << (5 + i);
            if nuevas & !antes & bit != 0 {
                lista.push_back(ahora);
                cambio = true;
            }
            while lista
                .front()
                .is_some_and(|&t| ahora.duration_since(t) >= Duration::from_secs(1))
            {
                lista.pop_front();
                cambio = true;
            }
        }
        cambio
    }
}

/// La entrada sintética sólo se permite con el juego en primer plano. Lunar
/// puede mostrar el cursor del sistema aun durante una partida activa.
fn entrada_juego(pid: u32) -> Result<(), EstadoEntrada> {
    if pid == 0 {
        return Err(EstadoEntrada::SinFoco);
    }
    let mut foreground_pid = 0;
    unsafe {
        GetWindowThreadProcessId(GetForegroundWindow(), &mut foreground_pid);
        if foreground_pid != pid {
            return Err(EstadoEntrada::SinFoco);
        }
    }
    Ok(())
}

fn cursor_visible() -> bool {
    let mut cursor = CURSORINFO {
        cbSize: std::mem::size_of::<CURSORINFO>() as u32,
        ..Default::default()
    };
    unsafe { GetCursorInfo(&mut cursor) != 0 && cursor.flags & CURSOR_SHOWING != 0 }
}

struct App {
    st: Estado,
    session: bridge::HudSession,
    scene: visible::Screen,
    salud_visual: visuales::Monitor,
    game_pid: Option<u32>,
    conoce_estado_juego: bool,
    dir: PathBuf,
    perfiles: Vec<PathBuf>,
    perfil: usize,
    aviso: Option<(String, Instant)>,
    clics: Pulsaciones,
    auto_clicker: AutoClicker,
    diagnostico_auto_clicker: DiagnosticoAutoClicker,
}

impl Default for App {
    fn default() -> Self {
        let dir = carpeta();
        let mut st = Estado::nuevo();
        if let Ok(s) = fs::read_to_string(dir.join("config.json")) {
            st.config = Config::parsear(&s);
            desarmar_modulos(&mut st.config);
        }
        Self {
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
}

impl App {
    /// Las ilustraciones ImGui usan el mismo estado y las mismas cajas que el
    /// panel interactivo; no mantienen una segunda configuración de controles.
    fn pintar_imgui(&self, ui: &imgui::Ui, w: i32, h: i32) {
        let st = &self.st;
        cow::pintar(
            ui,
            &st.config,
            w,
            h,
            st.menu_abierto,
            st.editando_hud || st.arrastre.is_some(),
            st.pestana,
            st.scroll,
        );
        if st.menu_abierto && !st.editando_hud && st.arrastre.is_none() {
            if let Some(i) = st.modulo_seleccionado {
                let mp = panel::layout_modulos_pagina(
                    &panel::layout_panel(w, h),
                    st.pestana,
                    st.scroll,
                    Some(i),
                    &st.config,
                    st.ritmo,
                );
                if mp.medallon.ancho() > 0 && visuales::opciones(MODULOS[i].id).is_empty() {
                    cow::medallon(
                        ui,
                        mp.medallon,
                        pintar_panel::aro_resumen(i, &st.config)
                            .apertura(st.progreso_aro(Instant::now())),
                        st.config.modulo_activo(i),
                    );
                }
            }
        }
    }

    fn avisar(&mut self, texto: impl Into<String>) {
        self.aviso = Some((
            texto.into(),
            Instant::now()
                + Duration::from_secs(
                    self.st.config.visuales.get("notifications", "duration") as u64
                ),
        ));
    }
    fn guardar(&mut self) {
        let mut preferencias = self.st.config.clone();
        desarmar_modulos(&mut preferencias);
        if escribir_archivo(&self.dir.join("config.json"), &preferencias.a_json()).is_err() {
            self.avisar("could not save changes");
        }
    }
    fn alternar(&mut self, esc: bool) {
        if self.st.edicion.is_some() {
            if esc {
                self.st.edicion = None;
                return;
            }
            self.confirmar_edicion();
        }
        if esc && self.st.editando_hud {
            if volver_al_panel(&mut self.st) {
                self.guardar();
            }
            return;
        }
        if soltar(&mut self.st) {
            self.guardar();
        }
        if esc && estado::volver_a_lista(&mut self.st) {
            return;
        }
        if cambiar_menu(&mut self.st, if esc { Some(false) } else { None }) == Some(true) {
            self.perfiles = perfiles::listar();
            self.perfil = self.perfil.min(self.perfiles.len().saturating_sub(1));
            self.aviso = None;
        }
        self.clics = Pulsaciones::default();
        self.auto_clicker.suspender();
    }
    fn ocultar(&mut self) {
        let _ = self.session.stop();
        self.scene = visible::Screen::default();
        self.salud_visual = visuales::Monitor::default();
        modules::actualizar_puente(None);
        modules::motivo_puente(None);
        if soltar(&mut self.st) {
            self.guardar();
        }
        self.st.cancelar_captura_auto_clicker();
        cambiar_menu(&mut self.st, Some(false));
        self.st.visible = false;
        self.st.teclas = 0;
        self.clics = Pulsaciones::default();
        self.auto_clicker.suspender();
    }
    fn mover(&mut self, x: i32, y: i32) {
        self.st.cursor = (x, y);
        let (_, _, w, h) = self.st.geometria;
        movimiento(&mut self.st, w, h, x, y);
    }
    fn confirmar_edicion(&mut self) {
        if let Some(edicion) = self.st.edicion.take() {
            if edicion.confirmar(&mut self.st.config.visuales) {
                self.guardar();
            }
        }
    }
    fn clic(&mut self, x: i32, y: i32) {
        self.confirmar_edicion();
        let (_, _, w, h) = self.st.geometria;
        self.st.cursor = (x, y);
        let efecto = clic_abajo(&mut self.st, w, h, x, y);
        if efecto.cerrar_menu {
            self.auto_clicker.suspender();
            if efecto.guardar {
                self.guardar();
            }
            return;
        }
        match self.st.hover {
            Some(Hover::Perfil) if !self.perfiles.is_empty() => {
                self.perfil = (self.perfil + 1) % self.perfiles.len();
            }
            Some(Hover::Importar) => {
                if let Some(ruta) = self.perfiles.get(self.perfil) {
                    match perfiles::importar(ruta, &mut self.st.config) {
                        Ok(n) => {
                            self.avisar(format!("profile applied · {n} modules"));
                            self.guardar();
                        }
                        Err(e) => self.avisar(e),
                    }
                }
            }
            Some(Hover::InterruptorModulo(i)) if efecto.guardar => self.avisar_cambio_modulo(i),
            Some(Hover::RestablecerHud) => self.avisar("positions reset"),
            _ => {}
        }
        if efecto.guardar {
            self.guardar();
        }
    }
    fn avisar_cambio_modulo(&mut self, i: usize) {
        if self.st.config.visuales.sin_aviso.contains(MODULOS[i].id) {
            return;
        }
        if self.st.config.activo("notifications") || MODULOS[i].id == "notifications" {
            let estado = if self.st.config.modulo_activo(i) {
                "enabled"
            } else {
                "disabled"
            };
            self.avisar(format!("{} · {estado}", MODULOS[i].nombre));
        }
    }
    fn clic_derecho(&mut self, x: i32, y: i32) -> bool {
        self.confirmar_edicion();
        let (_, _, w, h) = self.st.geometria;
        self.st.cursor = (x, y);
        alternar_detalles(&mut self.st, w, h, x, y)
    }
    fn soltar(&mut self) {
        if soltar(&mut self.st) {
            self.guardar();
        }
    }
    fn rueda(&mut self, delta: i32) {
        self.confirmar_edicion();
        let (_, _, w, h) = self.st.geometria;
        if rueda(&mut self.st, delta, w, h) {
            self.mover(self.st.cursor.0, self.st.cursor.1);
        }
    }
    fn siguiente_click(&self) -> Option<Instant> {
        self.auto_clicker.siguiente_tick()
    }
    fn actualizar_partida(&mut self, pid: u32, puente_listo: Option<bridge::Features>) -> bool {
        let cambio = modules::actualizar_puente(puente_listo);
        let nueva = self.game_pid.replace(pid).is_some_and(|prev| prev != pid);
        if nueva {
            self.conoce_estado_juego = false;
            self.auto_clicker.suspender();
            desarmar_modulos(&mut self.st.config);
        }
        // If the player leaves a private world, a previous opt-in must not
        // operate the next inventory or consume items after reconnecting.
        if cambio {
            for (i, m) in MODULOS.iter().enumerate() {
                if m.solo_local() && !m.disponible() {
                    self.st.config.modulos[i] = false;
                }
            }
        }
        self.conoce_estado_juego |= puente_listo.is_some();
        cambio || nueva
    }
    fn entrada_suspendida(&self, puente: Option<bridge::Features>) -> bool {
        // Mantener el Auto Clicker local en perfiles sin agente. Si una partida
        // ya informó su estado, nunca reutilizarlo tras salir del mundo.
        puente.map_or(self.conoce_estado_juego, |f| f.paused)
    }
    fn tick(&mut self, pid: u32, fin: &AtomicBool) -> bool {
        let ahora = Instant::now();
        let informe = bridge::report(pid);
        let puente = informe.ready;
        let mut pintar = self.actualizar_partida(pid, puente);
        pintar |= modules::motivo_puente(informe.reason);
        self.conoce_estado_juego |= informe.detected;
        if self.aviso.as_ref().is_some_and(|a| ahora >= a.1) {
            self.aviso = None;
            pintar = true;
        }
        let mut teclas = 0;
        for (i, vk) in [VK_W, VK_A, VK_S, VK_D, VK_SPACE, VK_LBUTTON, VK_RBUTTON]
            .into_iter()
            .enumerate()
        {
            if unsafe { GetAsyncKeyState(vk as i32) } < 0 {
                teclas |= 1 << i;
            }
        }
        let activas = if self.st.menu_abierto { 0 } else { teclas };
        let clic = self.clics.contar(ahora, self.st.teclas, activas);
        let prev = self.clics.botones[0].len();
        let entrada = if self.st.menu_abierto || self.entrada_suspendida(puente) {
            Err(EstadoEntrada::Menu)
        } else if !self.st.visible {
            Err(EstadoEntrada::SinFoco)
        } else {
            entrada_juego(pid)
        };
        let en_ejecucion = !fin.load(Ordering::Acquire);
        let listo = entrada.is_ok() && en_ejecucion;
        let inventario = en_ejecucion
            && puente.is_some_and(|f| f.paused)
            && self.st.visible
            && !self.st.menu_abierto
            && entrada_juego(pid).is_ok();
        let permisos = if listo || inventario {
            modules::activas(&self.st.config, inventario)
        } else {
            0
        };
        let legacy = puente.is_some_and(|f| f.hud == HudProtocol::Basic);
        pintar |= self.scene.update_for_protocol(pid, permisos, ahora, legacy);
        if let Some(mensaje) = self
            .salud_visual
            .comprobar(ahora, permisos, self.scene.status())
        {
            self.avisar(mensaje);
            pintar = true;
        }
        if self
            .session
            .publish(
                pid,
                bridge::Permissions {
                    modules: permisos,
                    aim: listo && self.st.config.activo("aim_assist"),
                    jump: listo && self.st.config.activo("jump_reset"),
                    sprint: listo && self.st.config.activo("sprint"),
                    no_jump_delay: listo && self.st.config.activo("no_jump_delay"),
                },
                ahora,
            )
            .is_err()
        {
            desarmar_modulos(&mut self.st.config);
            self.avisar("could not update game session");
            pintar = true;
        }
        let tecla = self.st.config.auto_clicker_key;
        let tecla_abajo = tecla != 0 && unsafe { GetAsyncKeyState(tecla as i32) } < 0;
        let activar = self.auto_clicker.tecla_pulsada(tecla_abajo, listo)
            && self.st.config.auto_clicker_activacion == ActivacionAutoClicker::Toggle;
        if activar {
            if let Some(i) = modules::indice_por_id("auto_clicker") {
                self.st.config.alternar_modulo(i);
                self.avisar_cambio_modulo(i);
                self.guardar();
            }
            pintar = true;
        }
        let boton = activas & (1 << 5) != 0;
        let activo = self.st.config.auto_clicker_activo();
        let mut diagnostico = if !activo {
            None
        } else if let Err(razon) = entrada {
            Some(razon)
        } else if (self.st.config.auto_clicker_activacion == ActivacionAutoClicker::Hold && !boton)
            || (self.st.config.auto_clicker_activacion == ActivacionAutoClicker::Toggle && boton)
        {
            Some(EstadoEntrada::Boton)
        } else {
            Some(EstadoEntrada::Esperando)
        };
        if let Some(tipo) = self
            .auto_clicker
            .avanzar(Instant::now(), &self.st.config, listo, boton)
        {
            // El foco o el estado físico pueden cambiar entre el muestreo y
            // SendInput. Se comprueban de nuevo antes de emitir el par.
            let entrada_final =
                if self.conoce_estado_juego && self.entrada_suspendida(bridge::report(pid).ready) {
                    Err(EstadoEntrada::Menu)
                } else {
                    entrada_juego(pid)
                };
            let sigue_abajo = unsafe { GetAsyncKeyState(VK_LBUTTON as i32) } < 0;
            let boton_correcto = match tipo {
                TipoClic::Manteniendo => sigue_abajo,
                TipoClic::Pulso => !sigue_abajo,
            };
            if entrada_final.is_ok() && boton_correcto && !fin.load(Ordering::Acquire) {
                let enviado = emitir_clic(tipo);
                let instante_envio = Instant::now();
                self.auto_clicker.confirmar_envio(enviado, instante_envio);
                if enviado {
                    self.clics.botones[0].push_back(instante_envio);
                    diagnostico = Some(EstadoEntrada::Enviado);
                } else {
                    if let Some(i) = modules::indice_por_id("auto_clicker") {
                        self.st.config.modulos[i] = false;
                    }
                    self.avisar("auto clicker stopped after an input error");
                    pintar = true;
                    diagnostico = Some(EstadoEntrada::ErrorEnvio);
                }
            } else {
                self.auto_clicker.suspender();
                diagnostico = Some(if boton_correcto {
                    entrada_final.err().unwrap_or(EstadoEntrada::SinFoco)
                } else {
                    EstadoEntrada::Boton
                });
            }
        }
        if let Some(estado) = diagnostico {
            self.diagnostico_auto_clicker.observar(
                estado,
                listo && cursor_visible(),
                ahora,
                &self.dir,
                pid,
            );
        }
        if (clic || prev != self.clics.botones[0].len() || teclas != self.st.teclas)
            && (self.st.config.keystrokes || self.st.config.activo("debug"))
        {
            pintar = true;
        }
        self.st.teclas = teclas;
        pintar || hud::animando()
    }
    unsafe fn pintar(&self, hdc: HDC, w: i32, h: i32) {
        let st = &self.st;
        let color = if st.menu_abierto {
            rgb(10, 9, 14)
        } else {
            rgb(255, 0, 255)
        };
        let fondo = CreateSolidBrush(color);
        FillRect(hdc, &Caja::nueva(0, 0, w, h).rect(), fondo);
        DeleteObject(fondo);
        SetBkMode(hdc, TRANSPARENT as i32);
        let tema = tema(st.config.acento);
        if !st.menu_abierto && st.visible {
            self.scene.draw(hdc, w, h, &tema, &st.config);
        }
        let solo_hud = st.editando_hud || st.arrastre.is_some();
        if solo_hud {
            let ancho = (w - 12).clamp(120, 148);
            let l = (w - ancho) / 2;
            let y = if st.cursor.1 < 66 { h - 49 } else { 15 };
            hud::etiqueta(
                hdc,
                Caja::nueva(l, y, l + ancho, y + 32),
                "esc to return",
                &tema,
            );
        }
        let aviso = self.aviso.as_ref().map(|a| a.0.as_str());
        hud::pintar_hud(
            hdc,
            w,
            h,
            &st.config,
            st.menu_abierto,
            st.hover_hud,
            st.arrastre.map(|a| a.elemento),
            self.clics.botones.each_ref().map(VecDeque::len),
            (st.config.activo("debug") && st.config.visuales.on("debug", "frames"))
                .then(|| self.scene.resumen())
                .as_deref(),
            aviso,
            (st.menu_abierto && !solo_hud).then(|| panel::layout_panel(w, h).panel),
        );
        if st.menu_abierto && !solo_hud {
            let perfil = self
                .perfiles
                .get(self.perfil)
                .and_then(|p| p.file_stem())
                .and_then(|n| n.to_str());
            pintar_panel::pintar_panel(hdc, w, h, st, perfil);
            if let Some(aviso) = aviso {
                let lp = panel::layout_panel(w, h);
                let caja = hud::layout_hud(w, h, &st.config).aviso;
                if caja.solapa(lp.panel) {
                    hud::notificacion(
                        hdc,
                        panel::aviso_temporal(w, h, st.cursor.1),
                        aviso,
                        &st.config,
                    );
                }
            }
        }
    }
}

#[cfg(test)]
mod tests;
