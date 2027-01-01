//! HUD movible: Watermark, ArrayList y Keystrokes.

use crate::{
    config::{Config, CpsAutoClicker, Posicion, PALETA},
    grafico::{
        contorno, crear_fuente, degradado, escribir, mezclar_ref, pintar_circulo, pintar_relleno,
        rgb, superficie, tema, tema_panel, titulo, Caja, Tema,
    },
    modules::{Categoria, MODULOS},
};
use std::{
    cell::RefCell,
    collections::BTreeMap,
    time::{Duration, Instant},
};
use windows_sys::Win32::{
    Graphics::Gdi::{
        CreateFontW, DeleteObject, DEFAULT_CHARSET, DT_CENTER, DT_END_ELLIPSIS, DT_LEFT, DT_RIGHT,
        FW_NORMAL, FW_SEMIBOLD, HDC, HFONT, NONANTIALIASED_QUALITY,
    },
    UI::Input::KeyboardAndMouse::{
        GetAsyncKeyState, VK_A, VK_D, VK_LBUTTON, VK_RBUTTON, VK_S, VK_SPACE, VK_W,
    },
};

pub const MARGEN: i32 = 14;
pub const ALTO_WATERMARK: i32 = 44;
pub const ANCHO_WATERMARK: i32 = 174;
pub const ANCHO_ARRAYLIST: i32 = 178;
pub const ALTO_ITEM_ARRAYLIST: i32 = 24;
pub const SEPARACION_ARRAYLIST: i32 = 3;
pub const ANCHO_KEYSTROKES: i32 = 110;
pub const ALTO_KEYSTROKES: i32 = 114;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ElementoHud {
    Watermark,
    ArrayList,
    Keystrokes,
    Debug,
    Notifications,
}

impl ElementoHud {
    pub const TODOS: [ElementoHud; 5] = [
        ElementoHud::Watermark,
        ElementoHud::ArrayList,
        ElementoHud::Keystrokes,
        ElementoHud::Debug,
        ElementoHud::Notifications,
    ];

    pub const fn indice(self) -> usize {
        match self {
            ElementoHud::Watermark => 0,
            ElementoHud::ArrayList => 1,
            ElementoHud::Keystrokes => 2,
            ElementoHud::Debug => 3,
            ElementoHud::Notifications => 4,
        }
    }
}

pub struct HudLayout {
    pub watermark: Caja,
    pub arraylist: Caja,
    pub keystrokes: Caja,
    pub debug: Caja,
    pub aviso: Caja,
    items: Vec<Fila>,
}

const LISTA: &str = "mod_overlay";
const AVISOS: &str = "notifications";
const TECLAS: &str = "gui";

// Windows interpreta el magenta exacto como transparencia en esta ventana.
fn color_visible(color: u32) -> u32 {
    if color == rgb(255, 0, 255) {
        rgb(254, 0, 255)
    } else {
        color
    }
}

struct Fila {
    id: &'static str,
    texto: String,
    color: u32,
}

fn detalle(cfg: &Config, id: &str) -> String {
    match id {
        "auto_clicker" if cfg.auto_clicker_cps_modo == CpsAutoClicker::Range => format!(
            "{}–{} cps",
            cfg.auto_clicker_min_cps, cfg.auto_clicker_max_cps
        ),
        "auto_clicker" => format!("{} cps", cfg.auto_clicker_cps),
        "aim_assist" => cfg.aim_modo.clave().to_owned(),
        "jump_reset" => format!("{}%", cfg.jump_reset_chance_pct),
        "fullbright" => format!("{}%", cfg.visuales.get(id, "brightness")),
        AVISOS => format!("{} s", cfg.visuales.get(id, "duration")),
        _ => "on".to_owned(),
    }
}

fn filas(cfg: &Config, previa: bool) -> Vec<Fila> {
    let mut items = Vec::new();
    let v = &cfg.visuales;
    let ocultos = if v.on(LISTA, "hide") {
        v.texto(LISTA, "hidden")
    } else {
        ""
    };
    let sufijo = v.get(LISTA, "suffix");
    let base = cfg.acento.colorref();
    let modo = v.get(LISTA, "color_mode");
    let color = if modo == 1 {
        tema_panel().acento
    } else {
        v.color(LISTA, base)
    };
    let mut agregar = |id: &'static str, nombre: &str, categoria: Categoria| {
        if v.sin_lista.contains(id) {
            return;
        }
        if ocultos
            .split(',')
            .map(str::trim)
            .any(|s| s.eq_ignore_ascii_case(nombre) || s.eq_ignore_ascii_case(id))
        {
            return;
        }
        let texto = match sufijo {
            1 => format!("{nombre} · {}", categoria.nombre()),
            2 => format!("{nombre} · {} · {}", categoria.nombre(), detalle(cfg, id)),
            _ => nombre.to_owned(),
        };
        let color = if modo == 2 {
            PALETA[categoria.indice()].0.colorref()
        } else {
            color
        };
        items.push(Fila { id, texto, color });
    };
    if v.on(LISTA, "hud") && cfg.watermark {
        agregar("watermark", "watermark", Categoria::Hud);
    }
    if v.on(LISTA, "hud") && !previa && cfg.keystrokes {
        agregar("keystrokes", "keystrokes", Categoria::Hud);
    }
    for (i, modulo) in MODULOS.iter().enumerate() {
        let incluir = if previa {
            matches!(modulo.id, "player_esp" | "fullbright" | "auto_clicker")
        } else {
            modulo.id != LISTA && cfg.modulo_activo(i)
        };
        if incluir {
            agregar(modulo.id, modulo.nombre, modulo.categoria);
        }
    }
    match v.get(LISTA, "order") {
        1 => items.sort_by(|a, b| a.texto.cmp(&b.texto)),
        2 => items.sort_by_cached_key(|item| std::cmp::Reverse(item.texto.chars().count())),
        _ => {}
    }
    let texto = v.texto(LISTA, "text").trim();
    if v.on(LISTA, "custom") && !texto.is_empty() {
        items.insert(
            0,
            Fila {
                id: "custom",
                texto: texto.to_owned(),
                color: if v.on(LISTA, "set_custom_color") {
                    v.color_for(LISTA, "custom_color", base)
                } else if modo == 2 {
                    PALETA[Categoria::Hud.indice()].0.colorref()
                } else {
                    color
                },
            },
        );
    }
    items.truncate(v.get(LISTA, "limit") as usize);
    items
}

#[cfg(test)]
fn elementos_arraylist(cfg: &Config) -> Vec<String> {
    filas(cfg, false).into_iter().map(|f| f.texto).collect()
}

struct Medidas {
    ancho: i32,
    alto: i32,
    paso: i32,
}

impl Medidas {
    fn lista(cfg: &Config) -> Self {
        let v = &cfg.visuales;
        let escala = if v.on(LISTA, "rescale") {
            v.get(LISTA, "scale").clamp(50, 200) as i32
        } else {
            100
        };
        let px = |n: i32| (n * escala + 50) / 100;
        let extra = match v.get(LISTA, "suffix") {
            1 => 48,
            2 => 100,
            _ => 0,
        };
        let alto = px(ALTO_ITEM_ARRAYLIST).max(15);
        Self {
            ancho: px(ANCHO_ARRAYLIST + extra),
            alto,
            paso: alto + px(SEPARACION_ARRAYLIST),
        }
    }

    fn ajustar(&self, items: &mut Vec<Fila>, disponible: i32) -> i32 {
        let max = 1 + (disponible - self.alto).max(0) / self.paso;
        items.truncate(max as usize);
        // El editor conserva el área de arrastre cuando se ocultan todas las filas.
        self.alto + items.len().saturating_sub(1) as i32 * self.paso
    }
}

fn medidas_aviso(cfg: &Config) -> (i32, i32) {
    let px = cfg.visuales.get(AVISOS, "size").clamp(11, 20) as i32;
    ((248 * px + 7) / 14, px + 20)
}

fn alto_teclas(cfg: &Config) -> i32 {
    if cfg.visuales.on(TECLAS, "space") {
        ALTO_KEYSTROKES
    } else {
        ALTO_KEYSTROKES - 24
    }
}

fn caja_elemento(
    cfg: &Config,
    elemento: ElementoHud,
    w: i32,
    h: i32,
    ancho: i32,
    alto: i32,
    defecto_x: i32,
    defecto_y: i32,
) -> Caja {
    let pos = cfg.pos_hud(elemento.indice());
    let (x, y) = if pos.definida() {
        (pos.x, pos.y)
    } else {
        (defecto_x, defecto_y)
    };
    let ancho = ancho.min(w.max(0));
    let alto = alto.min(h.max(0));
    let x = x.clamp(0, (w - ancho).max(0));
    let y = y.clamp(0, (h - alto).max(0));
    Caja::nueva(x, y, x + ancho, y + alto)
}

pub fn layout_hud(w: i32, h: i32, cfg: &Config) -> HudLayout {
    let watermark = caja_elemento(
        cfg,
        ElementoHud::Watermark,
        w,
        h,
        ANCHO_WATERMARK,
        ALTO_WATERMARK,
        MARGEN,
        MARGEN,
    );
    let medidas = Medidas::lista(cfg);
    let mut items = filas(cfg, false);
    let alto = medidas.ajustar(&mut items, h - 2 * MARGEN);
    let arraylist = caja_elemento(
        cfg,
        ElementoHud::ArrayList,
        w,
        h,
        medidas.ancho,
        alto,
        w - MARGEN - medidas.ancho,
        MARGEN,
    );
    let alto_teclas = alto_teclas(cfg);
    let keystrokes = caja_elemento(
        cfg,
        ElementoHud::Keystrokes,
        w,
        h,
        ANCHO_KEYSTROKES,
        alto_teclas,
        MARGEN,
        h - MARGEN - alto_teclas,
    );
    let (aviso_w, aviso_h) = medidas_aviso(cfg);
    HudLayout {
        watermark,
        arraylist,
        keystrokes,
        debug: caja_elemento(
            cfg,
            ElementoHud::Debug,
            w,
            h,
            if cfg.visuales.on("debug", "frames") {
                300
            } else {
                168
            },
            if cfg.visuales.on("debug", "frames") {
                56
            } else {
                30
            },
            MARGEN,
            MARGEN + ALTO_WATERMARK + 6,
        ),
        aviso: caja_elemento(
            cfg,
            ElementoHud::Notifications,
            w,
            h,
            aviso_w,
            aviso_h,
            w - aviso_w - MARGEN,
            h - aviso_h - MARGEN,
        ),
        items,
    }
}

/// Caja visible de un elemento HUD según la configuración actual.
pub fn caja_elemento_hud(elemento: ElementoHud, w: i32, h: i32, cfg: &Config) -> Caja {
    let layout = layout_hud(w, h, cfg);
    match elemento {
        ElementoHud::Watermark => layout.watermark,
        ElementoHud::ArrayList => layout.arraylist,
        ElementoHud::Keystrokes => layout.keystrokes,
        ElementoHud::Debug => layout.debug,
        ElementoHud::Notifications => layout.aviso,
    }
}

/// Mueve un elemento del HUD manteniéndolo dentro de la pantalla.
pub fn mover_hud(cfg: &mut Config, elemento: ElementoHud, x: i32, y: i32, w: i32, h: i32) -> bool {
    let caja = caja_elemento_hud(elemento, w, h, cfg);
    let (ancho, alto) = (caja.ancho(), caja.alto());
    let x = x.clamp(0, (w - ancho).max(0));
    let y = y.clamp(0, (h - alto).max(0));
    let indice = elemento.indice();
    let anterior = cfg.pos_hud(indice);
    if anterior == (Posicion { x, y }) {
        return false;
    }
    cfg.fijar_pos_hud(indice, x, y);
    true
}

/// La franja izquierda queda disponible para arrastrar la lista en el editor.
pub fn modulo_bajo_cursor(w: i32, h: i32, cfg: &Config, x: i32, y: i32) -> Option<usize> {
    if !cfg.arraylist || !cfg.visuales.on(LISTA, "click") {
        return None;
    }
    let layout = layout_hud(w, h, cfg);
    let c = layout.arraylist;
    let m = Medidas::lista(cfg);
    if elemento_bajo_cursor(&layout, cfg, x, y) != Some(ElementoHud::ArrayList)
        || c.ancho() < m.alto + 16
        || c.alto() < m.alto
        || x < c.l + m.alto
        || (y - c.t) % m.paso >= m.alto
    {
        return None;
    }
    let fila = layout.items.get(((y - c.t) / m.paso) as usize)?;
    crate::modules::indice_por_id(fila.id)
}

/// Devuelve el elemento del HUD bajo el cursor (solo elementos activos).
pub fn hud_bajo_cursor(w: i32, h: i32, cfg: &Config, x: i32, y: i32) -> Option<ElementoHud> {
    elemento_bajo_cursor(&layout_hud(w, h, cfg), cfg, x, y)
}

fn elemento_bajo_cursor(layout: &HudLayout, cfg: &Config, x: i32, y: i32) -> Option<ElementoHud> {
    if cfg.activo("notifications") && layout.aviso.contiene(x, y) {
        return Some(ElementoHud::Notifications);
    }
    if cfg.activo("debug") && layout.debug.contiene(x, y) {
        return Some(ElementoHud::Debug);
    }
    if cfg.keystrokes && layout.keystrokes.contiene(x, y) {
        return Some(ElementoHud::Keystrokes);
    }
    if cfg.arraylist && layout.arraylist.contiene(x, y) {
        return Some(ElementoHud::ArrayList);
    }
    if cfg.watermark && layout.watermark.contiene(x, y) {
        return Some(ElementoHud::Watermark);
    }
    None
}

fn tecla_pulsada(vk: u16) -> bool {
    (unsafe { GetAsyncKeyState(vk as i32) } as u16 & 0x8000) != 0
}

struct FuentesHud {
    semibold: HFONT,
    chico: HFONT,
    mini: HFONT,
}

impl FuentesHud {
    unsafe fn crear() -> Self {
        Self {
            semibold: unsafe { crear_fuente(16, FW_SEMIBOLD, "Segoe UI Semibold") },
            chico: unsafe { crear_fuente(12, FW_NORMAL, "Segoe UI") },
            mini: unsafe { crear_fuente(11, FW_SEMIBOLD, "Segoe UI Semibold") },
        }
    }
}

// Los HFONT son objetos GDI de proceso y se reutilizan en cada repintado.
unsafe impl Send for FuentesHud {}
unsafe impl Sync for FuentesHud {}

fn fuentes_hud() -> &'static FuentesHud {
    static FUENTES: std::sync::OnceLock<FuentesHud> = std::sync::OnceLock::new();
    FUENTES.get_or_init(|| unsafe { FuentesHud::crear() })
}

unsafe fn dibujar_watermark(hdc: HDC, caja: Caja, tema: &Tema, fuentes: &FuentesHud) {
    unsafe {
        let Caja { l, t, r, b } = caja;
        superficie(
            hdc,
            caja,
            12,
            mezclar_ref(tema.fondo2, tema.acento, 22),
            tema.fondo,
            tema.borde,
        );
        let chip = Caja::nueva(r - 49, t + 11, r - 9, b - 11);
        let tinte = mezclar_ref(tema.fondo, tema.acento, 35);
        pintar_relleno(hdc, chip, 6, tinte, mezclar_ref(tinte, tema.acento, 42), 1);
        escribir(
            hdc,
            "MooClient",
            Caja::nueva(l + 46, t, r - 49, b - 1),
            fuentes.semibold,
            tema.texto,
            DT_LEFT,
        );
        escribir(
            hdc,
            "1.8.9",
            chip,
            fuentes.mini,
            tema.acento_claro,
            DT_CENTER,
        );
    }
}

struct Fuente(HFONT);

impl Drop for Fuente {
    fn drop(&mut self) {
        unsafe {
            DeleteObject(self.0);
        }
    }
}

#[derive(Default)]
struct Entradas {
    inicios: BTreeMap<&'static str, Instant>,
    pendiente: bool,
}

const DURACION: Duration = Duration::from_millis(170);

impl Entradas {
    fn actualizar(&mut self, filas: &[Fila], ahora: Instant) {
        self.inicios
            .retain(|id, _| filas.iter().any(|f| f.id == *id));
        for f in filas {
            self.inicios.entry(f.id).or_insert(ahora);
        }
        self.pendiente = self
            .inicios
            .values()
            .any(|&t| ahora.saturating_duration_since(t) < DURACION);
    }

    fn margen(&self, id: &str, ahora: Instant, ancho: i32) -> i32 {
        let Some(&desde) = self.inicios.get(id) else {
            return 0;
        };
        let t = ahora.saturating_duration_since(desde).as_secs_f32() / DURACION.as_secs_f32();
        ((1.0 - t.min(1.0)).powi(3) * (ancho / 6) as f32).round() as i32
    }
}

thread_local! {
    static FUENTES: RefCell<BTreeMap<(i32, bool), Fuente>> = RefCell::new(BTreeMap::new());
    static ENTRADAS: RefCell<Entradas> = RefCell::new(Entradas::default());
}

/// El último repintado deja la fila en su posición exacta.
pub fn animando() -> bool {
    ENTRADAS.with(|e| e.borrow().pendiente)
}

fn fuente(px: i32, suave: bool) -> HFONT {
    if suave && px == 12 {
        return fuentes_hud().chico;
    }
    FUENTES.with(|cache| {
        cache
            .borrow_mut()
            .entry((px, suave))
            .or_insert_with(|| unsafe {
                Fuente(if suave {
                    crear_fuente(px, FW_NORMAL, "Segoe UI")
                } else {
                    CreateFontW(
                        -px,
                        0,
                        0,
                        0,
                        FW_NORMAL as i32,
                        0,
                        0,
                        0,
                        u32::from(DEFAULT_CHARSET),
                        0,
                        0,
                        u32::from(NONANTIALIASED_QUALITY),
                        0,
                        windows_sys::core::w!("Segoe UI"),
                    )
                })
            })
            .0
    })
}

unsafe fn rotulo(
    hdc: HDC,
    caja: Caja,
    label: &str,
    fuente: HFONT,
    color: u32,
    sombra: bool,
    formato: u32,
) {
    if caja.ancho() < 1 || caja.alto() < 1 {
        return;
    }
    if sombra {
        let fondo = Caja::nueva(caja.l + 1, caja.t + 1, caja.r + 1, caja.b + 1);
        escribir(
            hdc,
            label,
            fondo,
            fuente,
            rgb(8, 8, 10),
            formato | DT_END_ELLIPSIS,
        );
    }
    escribir(hdc, label, caja, fuente, color, formato | DT_END_ELLIPSIS);
}

unsafe fn dibujar_arraylist(
    hdc: HDC,
    caja: Caja,
    items: &[Fila],
    cfg: &Config,
    animacion: Option<(&Entradas, Instant)>,
) {
    let m = Medidas::lista(cfg);
    if caja.ancho() < m.alto + 16 || caja.alto() < m.alto || items.is_empty() {
        return;
    }
    let tema = tema(cfg.acento);
    let fondo = cfg.visuales.on(LISTA, "background");
    let sombra = cfg.visuales.on(LISTA, "shadow");
    let tipo = fuente((m.alto / 2 + 1).max(10), cfg.visuales.on(LISTA, "smooth"));
    for (i, item) in items.iter().enumerate() {
        let y = caja.t + i as i32 * m.paso;
        if y + m.alto > caja.b {
            break;
        }
        let margen = animacion.map_or(0, |(a, ahora)| a.margen(item.id, ahora, caja.ancho()));
        let mut fila = Caja::nueva(caja.l, y, caja.r - margen, y + m.alto);
        let label = if item.id == "custom" {
            item.texto.clone()
        } else {
            titulo(&item.texto)
        };
        // Con interacción habilitada se conserva el ancho completo de la zona de clic.
        if fondo && !cfg.visuales.on(LISTA, "click") {
            use windows_sys::Win32::{
                Foundation::SIZE,
                Graphics::Gdi::{GetTextExtentPoint32W, SelectObject},
            };
            let s = crate::grafico::a_utf16(&label);
            let mut tam = SIZE::default();
            let fuente_previa = SelectObject(hdc, tipo);
            if GetTextExtentPoint32W(hdc, s.as_ptr(), (s.len() - 1) as i32, &mut tam) != 0 {
                fila.l = fila.l.max(fila.r - tam.cx - 34);
            }
            SelectObject(hdc, fuente_previa);
        }
        let color = color_visible(item.color);
        if fondo {
            superficie(
                hdc,
                fila,
                6,
                mezclar_ref(tema.fondo2, color, 12),
                tema.fondo,
                tema.borde_suave,
            );
        }
        let cy = fila.t + m.alto / 2;
        let x = fila.r - 11;
        if fondo {
            pintar_circulo(
                hdc,
                x,
                cy,
                6,
                mezclar_ref(tema.fondo, color, 36),
                tema.fondo2,
            );
        }
        pintar_circulo(hdc, x, cy, 3, color, color);
        let texto = Caja::nueva(fila.l + 7, fila.t, fila.r - 22, fila.b);
        rotulo(hdc, texto, &label, tipo, color, sombra, DT_RIGHT);
    }
}

pub unsafe fn notificacion(hdc: HDC, caja: Caja, label: &str, cfg: &Config) {
    if caja.ancho() < 12 || caja.alto() < 12 {
        return;
    }
    let tema = tema(cfg.acento);
    let v = &cfg.visuales;
    let color = color_visible(v.color(AVISOS, tema.acento));
    let borde = color_visible(v.color_for(AVISOS, "accent", tema.acento));
    let tipo = fuente(v.get(AVISOS, "size").clamp(11, 20) as i32, true);
    if v.on(AVISOS, "background") {
        superficie(
            hdc,
            caja,
            9,
            mezclar_ref(tema.fondo2, borde, 16),
            tema.fondo,
            tema.borde_suave,
        );
        let x = caja.l + 16;
        let y = (caja.t + caja.b) / 2;
        pintar_circulo(hdc, x, y, 8, mezclar_ref(tema.fondo, borde, 56), borde);
        escribir(
            hdc,
            "i",
            Caja::nueva(x - 6, y - 9, x + 6, y + 8),
            fuentes_hud().mini,
            borde,
            DT_CENTER,
        );
    }
    let texto = Caja::nueva(
        caja.l + if v.on(AVISOS, "background") { 27 } else { 5 },
        caja.t + 1,
        caja.r - 5,
        caja.b - 1,
    );
    rotulo(
        hdc,
        texto,
        label,
        tipo,
        color,
        v.on(AVISOS, "shadow"),
        DT_CENTER,
    );
}

fn luminancia(color: u32) -> f32 {
    let canal = |shift: u32| {
        let n = ((color >> shift) & 255) as f32 / 255.0;
        if n <= 0.04045 {
            n / 12.92
        } else {
            ((n + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * canal(0) + 0.7152 * canal(8) + 0.0722 * canal(16)
}

fn colores_teclas(cfg: &Config) -> [(u32, u32, u32); 2] {
    let t = tema(cfg.acento);
    let texto = color_visible(cfg.visuales.color(TECLAS, t.acento));
    let pulsado = color_visible(cfg.visuales.color_for(TECLAS, "pressed_color", t.acento));
    let contraste = |c| {
        if luminancia(c) > 0.179 {
            rgb(0, 0, 0)
        } else {
            rgb(255, 255, 255)
        }
    };
    // Conserva el color elegido, ajustando solo el otro lado del contraste.
    let fondo = if luminancia(texto) + 0.05 >= 4.5 * (luminancia(t.fondo2) + 0.05) {
        t.fondo2
    } else {
        contraste(texto)
    };
    let tinta = contraste(pulsado);
    [
        (fondo, t.borde, texto),
        (pulsado, mezclar_ref(pulsado, tinta, 90), tinta),
    ]
}

unsafe fn icono_raton(hdc: HDC, c: Caja, derecho: bool, fondo: u32, tinta: u32) {
    let x = c.l + 6;
    let y = (c.t + c.b) / 2 - 6;
    pintar_relleno(hdc, Caja::nueva(x, y, x + 10, y + 12), 4, fondo, tinta, 1);
    let lado = x + if derecho { 6 } else { 2 };
    pintar_relleno(
        hdc,
        Caja::nueva(lado, y + 2, lado + 2, y + 6),
        1,
        tinta,
        tinta,
        1,
    );
    pintar_relleno(
        hdc,
        Caja::nueva(x + 1, y + 6, x + 9, y + 7),
        0,
        tinta,
        tinta,
        1,
    );
}

unsafe fn dibujar_keystrokes(
    hdc: HDC,
    caja: Caja,
    cfg: &Config,
    cps: [usize; 2],
    pulsadas: [bool; 7],
) {
    let v = &cfg.visuales;
    let espacio = v.on(TECLAS, "space");
    let g = 4;
    let ancho = (caja.ancho() - 2 * g) / 3;
    let alto = (caja.alto() - 28 - if espacio { 24 } else { 0 }) / 2;
    if ancho < 22 || alto < 14 {
        return;
    }
    let colores = colores_teclas(cfg);
    let mini = fuentes_hud().mini;
    let dibujar = |i: usize, c: Caja, etiqueta: &str, tipo: HFONT, icono: bool| unsafe {
        let (fondo, borde, tinta) = colores[pulsadas[i] as usize];
        let presion = pulsadas[i];
        let mut texto = Caja::nueva(
            c.l,
            c.t + i32::from(presion) * 2,
            c.r,
            c.b - if presion { 0 } else { 2 },
        );
        let luz = if luminancia(fondo) > 0.8 || fondo == 0 {
            fondo
        } else {
            mezclar_ref(fondo, rgb(236, 244, 255), if presion { 46 } else { 16 })
        };
        let base = if luminancia(fondo) > 0.8 {
            fondo
        } else {
            mezclar_ref(fondo, 0, if presion { 0 } else { 86 })
        };
        if !presion {
            pintar_relleno(hdc, c, 6, rgb(10, 13, 21), rgb(10, 13, 21), 1);
        }
        superficie(hdc, texto, 6, luz, base, borde);
        if icono {
            icono_raton(hdc, texto, i == 6, fondo, tinta);
            texto.l += 15;
        }
        escribir(
            hdc,
            etiqueta,
            texto,
            tipo,
            tinta,
            DT_CENTER | DT_END_ELLIPSIS,
        );
    };
    let (teclas, tipo) = if v.on(TECLAS, "key_style") {
        (["↑", "←", "↓", "→"], fuente((alto - 2).min(16), true))
    } else {
        (["W", "A", "S", "D"], fuentes_hud().semibold)
    };
    for (i, letra) in teclas.iter().enumerate() {
        let columna = if i == 0 { 1 } else { i as i32 - 1 };
        let x = caja.l + columna * (ancho + g);
        let y = if i == 0 { caja.t } else { caja.t + alto + g };
        dibujar(
            i,
            Caja::nueva(x, y, x + ancho, y + alto),
            letra,
            tipo,
            false,
        );
    }
    let botones = ["LMB", "RMB"];
    let solo_cps = v.on(TECLAS, "cps_only");
    let iconos = !solo_cps && v.on(TECLAS, "mouse_style");
    let ancho = (caja.ancho() - g) / 2;
    let y = caja.t + 2 * (alto + g);
    for (i, valor) in cps.iter().enumerate() {
        let x = caja.l + i as i32 * (ancho + g);
        let label = if solo_cps || iconos {
            valor.to_string()
        } else {
            format!("{} {valor}", botones[i])
        };
        dibujar(
            5 + i,
            Caja::nueva(x, y, x + ancho, y + 20),
            &label,
            mini,
            iconos,
        );
    }
    if espacio {
        dibujar(
            4,
            Caja::nueva(caja.l, y + 24, caja.r, y + 44),
            "SPACE",
            mini,
            false,
        );
    }
}

/// Pinta el HUD completo. Si `editable` es true (menú abierto), marca los
/// elementos activos para que se puedan arrastrar.
pub unsafe fn pintar_hud(
    hdc: HDC,
    w: i32,
    h: i32,
    cfg: &Config,
    editable: bool,
    hover_hud: Option<ElementoHud>,
    arrastrando: Option<ElementoHud>,
    cps: [usize; 2],
    estado_visual: Option<&str>,
    aviso: Option<&str>,
    panel: Option<Caja>,
) {
    let tema = tema(cfg.acento);
    let layout = layout_hud(w, h, cfg);
    let fuentes = fuentes_hud();
    let se_ve = |caja| !panel.is_some_and(|p| p.solapa(caja));
    if cfg.watermark && se_ve(layout.watermark) {
        unsafe { dibujar_watermark(hdc, layout.watermark, &tema, fuentes) };
    }
    let mostrar = cfg.arraylist && se_ve(layout.arraylist);
    ENTRADAS.with(|estado| {
        let mut anim = estado.borrow_mut();
        let ahora = Instant::now();
        let animar = mostrar && !editable && cfg.visuales.on(LISTA, "animations");
        anim.actualizar(if animar { &layout.items } else { &[] }, ahora);
        if mostrar {
            unsafe {
                dibujar_arraylist(
                    hdc,
                    layout.arraylist,
                    &layout.items,
                    cfg,
                    animar.then_some((&anim, ahora)),
                )
            };
        }
    });
    if cfg.keystrokes && se_ve(layout.keystrokes) {
        let teclas = [VK_W, VK_A, VK_S, VK_D, VK_SPACE, VK_LBUTTON, VK_RBUTTON].map(tecla_pulsada);
        unsafe { dibujar_keystrokes(hdc, layout.keystrokes, cfg, cps, teclas) };
    }

    if cfg.activo("debug") && se_ve(layout.debug) {
        let label = format!("cps   {} / {}   ·   {} × {}", cps[0], cps[1], w, h);
        diagnostico(hdc, layout.debug, &label, estado_visual, &tema);
    }
    if let Some(label) = aviso.or_else(|| {
        (editable && panel.is_none() && cfg.activo("notifications")).then_some("notifications")
    }) {
        if se_ve(layout.aviso) {
            unsafe { notificacion(hdc, layout.aviso, label, cfg) };
        }
    }

    if editable {
        for elemento in ElementoHud::TODOS {
            let activo = match elemento {
                ElementoHud::Watermark => cfg.watermark,
                ElementoHud::ArrayList => cfg.arraylist,
                ElementoHud::Keystrokes => cfg.keystrokes,
                ElementoHud::Debug => cfg.activo("debug"),
                ElementoHud::Notifications => cfg.activo("notifications"),
            };
            if !activo {
                continue;
            }
            let caja = match elemento {
                ElementoHud::Watermark => layout.watermark,
                ElementoHud::ArrayList => layout.arraylist,
                ElementoHud::Keystrokes => layout.keystrokes,
                ElementoHud::Debug => layout.debug,
                ElementoHud::Notifications => layout.aviso,
            };
            let resaltado = hover_hud == Some(elemento) || arrastrando == Some(elemento);
            if !se_ve(caja) || (panel.is_some() && !resaltado) {
                continue;
            }
            let color = if resaltado {
                tema.acento_claro
            } else {
                mezclar_ref(tema.acento, tema.fondo, 110)
            };
            let grosor = if resaltado { 2 } else { 1 };
            unsafe { contorno(hdc, caja, color, grosor) };
        }
    }
}

/// Fondo de demostración del editor. Nunca se dibuja sobre el mundo.
pub(crate) unsafe fn paisaje(hdc: HDC, c: Caja) {
    use windows_sys::Win32::{Foundation::POINT, Graphics::Gdi::*};
    let (w, h) = (c.ancho(), c.alto());
    let x = |i: i32| c.l + w * i / 1000;
    let y = |i: i32| c.t + h * i / 1000;
    let horizonte = y(675);
    degradado(
        hdc,
        Caja::nueva(c.l, c.t, c.r, horizonte),
        rgb(25, 38, 78),
        rgb(121, 130, 197),
    );
    degradado(
        hdc,
        Caja::nueva(c.l, y(410), c.r, horizonte),
        rgb(83, 94, 150),
        rgb(255, 168, 162),
    );
    let luna = (x(551), y(444));
    for (r, col) in [
        (88, rgb(115, 115, 170)),
        (73, rgb(152, 137, 179)),
        (61, rgb(255, 226, 212)),
    ] {
        pintar_circulo(hdc, luna.0, luna.1, h * r / 1000, col, col);
    }
    let estado = SaveDC(hdc);
    if estado == 0 {
        return;
    }
    SelectObject(hdc, GetStockObject(DC_BRUSH));
    SelectObject(hdc, GetStockObject(NULL_PEN));
    let poligono = |p: &[POINT], tinta| {
        SetDCBrushColor(hdc, tinta);
        Polygon(hdc, p.as_ptr(), p.len() as i32);
    };
    for i in 1..92 {
        let (a, b) = (x(i * 73 % 999), y((i * i * 73 + 23) % 350));
        let d = if i % 9 == 0 { 2 } else { 1 };
        SetDCBrushColor(
            hdc,
            if i % 3 == 0 {
                rgb(218, 227, 255)
            } else {
                rgb(150, 168, 224)
            },
        );
        Rectangle(hdc, a, b, a + d, b + d);
    }
    for (capa, tono) in [
        (0, rgb(87, 83, 137)),
        (1, rgb(57, 63, 112)),
        (2, rgb(35, 45, 84)),
    ] {
        let perfil = match capa {
            0 => [
                432, 361, 449, 383, 491, 410, 479, 515, 554, 509, 560, 474, 386, 459, 372, 451, 399,
            ],
            1 => [
                315, 439, 393, 482, 552, 507, 546, 604, 577, 611, 553, 532, 483, 404, 482, 362, 422,
            ],
            _ => [
                502, 513, 581, 550, 588, 635, 613, 670, 650, 669, 644, 598, 619, 550, 575, 522, 500,
            ],
        };
        let mut p = [POINT { x: 0, y: 0 }; 19];
        for (i, n) in perfil.into_iter().enumerate() {
            p[i] = POINT {
                x: c.l + i as i32 * w / 16,
                y: y(n),
            };
        }
        p[17] = POINT {
            x: c.r,
            y: horizonte + 1,
        };
        p[18] = POINT {
            x: c.l,
            y: horizonte + 1,
        };
        poligono(&p, tono);
    }
    degradado(
        hdc,
        Caja::nueva(c.l, horizonte, c.r, c.b),
        rgb(159, 137, 178),
        rgb(28, 49, 92),
    );
    for i in 0..32 {
        let a = x(551 + (i * 61 % 139) - 65);
        let b = y(678 + i * 10);
        let d = w * (i * 7 % 47 + 9) / 1000;
        SetDCBrushColor(
            hdc,
            mezclar_ref(rgb(255, 206, 188), rgb(41, 58, 101), (i * 8) as u8),
        );
        Rectangle(hdc, a - d, b, a + d, b + (h / 210).max(1));
    }
    for lado in [0, 1] {
        let ax = |i| x(if lado == 0 { i } else { 1000 - i });
        let tinta = rgb(19, 29, 57);
        let punto = |i, j| POINT { x: ax(i), y: y(j) };
        let extremo = if lado == 0 { 370 } else { 295 };
        poligono(&[punto(0, 572), punto(extremo, 735), punto(0, 896)], tinta);
        for i in 0..38 {
            let n = i * extremo / 39;
            let b = 592 + 163 * i / 39;
            let alto = 42 + (i * 79 % 193) * (39 - i) / 27;
            for k in 0..3 {
                let a = b - alto + k * alto / 4;
                let d = (alto * (k + 4) / 44).max(4);
                poligono(
                    &[
                        punto(n - d, a + alto / 2),
                        punto(n, a),
                        punto(n + d, a + alto / 2),
                    ],
                    tinta,
                );
            }
        }
    }
    RestoreDC(hdc, estado);
}

pub unsafe fn escena(hdc: HDC, c: Caja, cfg: &Config) {
    use windows_sys::Win32::Graphics::Gdi::*;
    if c.ancho() <= 0 {
        return;
    }
    let estado = SaveDC(hdc);
    if estado == 0 {
        return;
    }
    if BeginPath(hdc) != 0
        && RoundRect(hdc, c.l, c.t, c.r, c.b, 24, 24) != 0
        && EndPath(hdc) != 0
        && SelectClipPath(hdc, RGN_AND) != 0
    {
        paisaje(hdc, c);
        let (x, y) = (c.l + 12, c.t + 12);
        if cfg.watermark {
            dibujar_watermark(
                hdc,
                Caja::nueva(x, y, x + ANCHO_WATERMARK, y + ALTO_WATERMARK),
                &tema(cfg.acento),
                fuentes_hud(),
            );
        }
        if cfg.keystrokes {
            let b = c.b - 12;
            dibujar_keystrokes(
                hdc,
                Caja::nueva(x, b - alto_teclas(cfg), x + ANCHO_KEYSTROKES, b),
                cfg,
                [6, 0],
                [true, false, false, true, false, true, false],
            );
        }
        if cfg.arraylist {
            let m = Medidas::lista(cfg);
            let mut items = filas(cfg, false);
            if items.is_empty() {
                items = filas(cfg, true);
            }
            let alto = m.ajustar(&mut items, c.alto() - 24);
            let l = (c.r - 12 - m.ancho).max(
                x + if cfg.watermark {
                    ANCHO_WATERMARK + 8
                } else {
                    ANCHO_KEYSTROKES + 8
                },
            );
            dibujar_arraylist(
                hdc,
                Caja::nueva(l, y, c.r - 12, y + alto),
                &items,
                cfg,
                None,
            );
        }
    }
    RestoreDC(hdc, estado);
}

pub unsafe fn vista_previa(hdc: HDC, c: Caja, cfg: &Config, id: &str) {
    if c.ancho() < 24 || c.alto() < 20 {
        return;
    }
    let centrar = |ancho: i32, alto: i32| {
        let w = ancho.min(c.ancho() - 16);
        let h = alto.min(c.alto() - 8);
        let x = c.l + (c.ancho() - w) / 2;
        let y = c.t + (c.alto() - h) / 2;
        Caja::nueva(x, y, x + w, y + h)
    };
    if id == TECLAS {
        let caja = centrar(ANCHO_KEYSTROKES, alto_teclas(cfg));
        dibujar_keystrokes(
            hdc,
            caja,
            cfg,
            [12, 3],
            [true, false, false, true, true, true, false],
        );
    } else if id == "debug" {
        let info = cfg
            .visuales
            .on(id, "frames")
            .then_some("ok · players 1 · blocks 1");
        diagnostico(
            hdc,
            centrar(300, if info.is_some() { 56 } else { 30 }),
            "cps   0 / 0   ·   1280 × 720",
            info,
            &tema(cfg.acento),
        );
    } else if id == AVISOS {
        let (w, h) = medidas_aviso(cfg);
        notificacion(hdc, centrar(w, h), "fullbright · enabled", cfg);
    } else {
        let m = Medidas::lista(cfg);
        let mut items = filas(cfg, true);
        let alto = m.ajustar(&mut items, c.alto() - 8);
        dibujar_arraylist(hdc, centrar(m.ancho, alto), &items, cfg, None);
    }
}

unsafe fn diagnostico(hdc: HDC, caja: Caja, label: &str, status: Option<&str>, tema: &Tema) {
    let Some(status) = status else {
        return etiqueta(hdc, caja, label, tema);
    };
    superficie(hdc, caja, 8, tema.fondo2, tema.fondo, tema.borde_suave);
    let mid = (caja.t + caja.b) / 2;
    escribir(
        hdc,
        label,
        Caja::nueva(caja.l + 4, caja.t + 3, caja.r - 4, mid),
        fuentes_hud().chico,
        tema.texto,
        DT_CENTER,
    );
    escribir(
        hdc,
        status,
        Caja::nueva(caja.l + 4, mid, caja.r - 4, caja.b - 3),
        fuentes_hud().chico,
        tema.acento_claro,
        DT_CENTER,
    );
}

pub unsafe fn etiqueta(hdc: HDC, caja: Caja, label: &str, tema: &Tema) {
    unsafe {
        superficie(hdc, caja, 8, tema.fondo2, tema.fondo, tema.borde_suave);
        escribir(
            hdc,
            label,
            Caja::nueva(caja.l + 5, caja.t, caja.r - 5, caja.b),
            fuentes_hud().chico,
            tema.texto,
            DT_CENTER,
        );
    }
}
#[cfg(test)]
mod tests {
    use super::*;

    fn ajustar(cfg: &mut Config, id: &'static str, clave: &str, valor: u32) {
        let op = crate::visuales::opciones(id)
            .iter()
            .find(|op| op.clave == clave)
            .unwrap();
        cfg.visuales.set(id, *op, valor);
    }

    #[test]
    fn la_lista_filtra_antes_de_ordenar_y_limitar() {
        let mut cfg = Config::default();
        cfg.alternar_modulo(crate::modules::indice_por_id("auto_clicker").unwrap());
        cfg.alternar_modulo(crate::modules::indice_por_id("debug").unwrap());
        ajustar(&mut cfg, LISTA, "order", 2);
        assert_eq!(
            elementos_arraylist(&cfg),
            ["auto clicker", "keystrokes", "watermark", "debug"]
        );
        ajustar(&mut cfg, LISTA, "order", 1);
        assert_eq!(
            elementos_arraylist(&cfg),
            ["auto clicker", "debug", "keystrokes", "watermark"]
        );
        cfg.visuales
            .set_texto(LISTA, "hidden", " AUTO_CLICKER , Keystrokes  ,water");
        ajustar(&mut cfg, LISTA, "hide", 1);
        assert_eq!(elementos_arraylist(&cfg), ["debug", "watermark"]);
        cfg.visuales.set_texto(LISTA, "hidden", "auto clicker");
        ajustar(&mut cfg, LISTA, "custom", 1);
        ajustar(&mut cfg, LISTA, "limit", 2);
        cfg.visuales.set_texto(LISTA, "text", "List");
        assert_eq!(elementos_arraylist(&cfg), ["List", "debug"]);
        assert!(cfg.activo("auto_clicker"));
        let previa = filas(&cfg, true);
        assert_eq!(previa.len(), 2);
        assert_eq!(previa[0].texto, "List");
        assert_eq!(previa[1].id, "fullbright");
    }

    #[test]
    fn sufijos_y_colores_de_lista_se_comparten_con_la_vista_previa() {
        let mut cfg = Config::default();
        cfg.alternar_modulo(crate::modules::indice_por_id("auto_clicker").unwrap());
        ajustar(&mut cfg, LISTA, "suffix", 1);
        ajustar(&mut cfg, LISTA, "color", 2);
        let lista = filas(&cfg, false);
        assert_eq!(lista[2].texto, "auto clicker · combat");
        assert_eq!(lista[2].color, PALETA[2].0.colorref());
        ajustar(&mut cfg, LISTA, "suffix", 2);
        ajustar(&mut cfg, LISTA, "color_mode", 1);
        let lista = filas(&cfg, false);
        assert!(lista[2].texto.ends_with(" cps"));
        assert_eq!(lista[2].color, tema_panel().acento);
        ajustar(&mut cfg, LISTA, "color_mode", 2);
        ajustar(&mut cfg, LISTA, "custom", 1);
        ajustar(&mut cfg, LISTA, "custom_color", 5);
        for previa in [true, false] {
            let lista = filas(&cfg, previa);
            assert_eq!(lista[0].color, PALETA[5].0.colorref());
            let clicker = lista.iter().find(|f| f.id == "auto_clicker").unwrap();
            assert_ne!(lista[1].color, clicker.color);
        }
        ajustar(&mut cfg, LISTA, "set_custom_color", 0);
        let lista = filas(&cfg, false);
        assert_eq!(lista[0].color, lista[1].color);
        assert_ne!(color_visible(rgb(255, 0, 255)), rgb(255, 0, 255));
    }

    #[test]
    fn clic_respeta_la_escala_el_orden_y_el_espacio_para_arrastrar() {
        let mut cfg = Config::default();
        let i = crate::modules::indice_por_id("debug").unwrap();
        cfg.alternar_modulo(i);
        ajustar(&mut cfg, LISTA, "order", 1);
        ajustar(&mut cfg, LISTA, "scale", 150);
        assert_eq!(Medidas::lista(&cfg).alto, 24);
        ajustar(&mut cfg, LISTA, "rescale", 1);
        ajustar(&mut cfg, LISTA, "custom", 1);
        let m = Medidas::lista(&cfg);
        assert_eq!(m.alto, 36);
        let c = layout_hud(800, 480, &cfg).arraylist;
        let x = c.r - 15;
        let y = c.t + m.paso + 1;
        assert_eq!(modulo_bajo_cursor(800, 480, &cfg, x, y), None);
        ajustar(&mut cfg, LISTA, "click", 1);
        assert_eq!(modulo_bajo_cursor(800, 480, &cfg, x, y), Some(i));
        assert_eq!(modulo_bajo_cursor(800, 480, &cfg, c.l + 3, y), None);
        assert_eq!(modulo_bajo_cursor(800, 480, &cfg, x, c.t + 4), None);
        assert_eq!(modulo_bajo_cursor(800, 480, &cfg, x, c.t + m.alto), None);
        assert_eq!(modulo_bajo_cursor(800, 480, &cfg, x, y + m.paso), None);
        mover_hud(&mut cfg, ElementoHud::Debug, x - 5, y - 5, 800, 480);
        assert_eq!(modulo_bajo_cursor(800, 480, &cfg, x, y), None);
    }

    #[test]
    fn escalar_y_mover_conserva_las_cajas_dentro_de_la_pantalla() {
        let mut cfg = Config::default();
        ajustar(&mut cfg, LISTA, "rescale", 1);
        ajustar(&mut cfg, LISTA, "suffix", 2);
        for (escala, fuente) in [(50, 11), (200, 20)] {
            ajustar(&mut cfg, LISTA, "scale", escala);
            ajustar(&mut cfg, AVISOS, "size", fuente);
            for (w, h) in [(1280, 720), (320, 108), (91, 30)] {
                for elemento in [ElementoHud::ArrayList, ElementoHud::Notifications] {
                    mover_hud(&mut cfg, elemento, 9999, 9999, w, h);
                    let c = caja_elemento_hud(elemento, w, h, &cfg);
                    assert_eq!((c.r, c.b), (w, h));
                    assert!(c.l >= 0 && c.t >= 0);
                }
            }
        }
    }

    #[test]
    fn la_animacion_termina_y_no_se_reinicia_al_repintar() {
        let mut anim = Entradas::default();
        let items = filas(&Config::default(), false);
        let inicio = Instant::now();
        anim.actualizar(&items, inicio);
        let id = items[0].id;
        assert!(anim.pendiente);
        assert!(anim.margen(id, inicio, 180) > anim.margen(id, inicio + DURACION / 2, 180));
        anim.actualizar(&items, inicio + DURACION);
        assert!(!anim.pendiente);
        assert_eq!(anim.margen(id, inicio + DURACION, 180), 0);
        anim.actualizar(&[], inicio + DURACION);
        assert!(anim.inicios.is_empty());
    }

    #[test]
    fn teclas_conservan_el_anclaje_y_el_contraste_al_cambiar_el_estilo() {
        let mut cfg = Config::default();
        let normal = layout_hud(854, 480, &cfg).keystrokes;
        assert_eq!((normal.ancho(), normal.alto()), (110, 114));
        ajustar(&mut cfg, TECLAS, "space", 0);
        let corta = layout_hud(854, 480, &cfg).keystrokes;
        assert_eq!((corta.l, corta.b, corta.alto()), (normal.l, normal.b, 90));
        assert_eq!(
            hud_bajo_cursor(854, 480, &cfg, normal.l + 2, normal.t + 3),
            None
        );
        mover_hud(&mut cfg, ElementoHud::Keystrokes, 9999, 9999, 854, 480);
        assert_eq!(cfg.pos_keystrokes, Posicion { x: 744, y: 390 });
        ajustar(&mut cfg, TECLAS, "space", 1);
        assert_eq!(layout_hud(854, 480, &cfg).keystrokes.b, 480);
        for i in 0..PALETA.len() as u32 {
            ajustar(&mut cfg, TECLAS, "color", i);
            ajustar(&mut cfg, TECLAS, "pressed_color", i);
            for (fondo, _, tinta) in colores_teclas(&cfg) {
                let (x, y) = (luminancia(fondo), luminancia(tinta));
                assert!((x.max(y) + 0.05) / (x.min(y) + 0.05) >= 4.5);
            }
        }
    }

    #[test]
    fn las_vistas_previas_se_actualizan_sin_salir_del_recuadro() {
        use std::ptr::null_mut;
        use windows_sys::Win32::Graphics::Gdi::*;
        let (w, h) = (224, 120);
        let c = Caja::nueva(10, 10, w - 10, h - 10);
        let mut info = BITMAPINFO::default();
        info.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
        info.bmiHeader.biWidth = w;
        info.bmiHeader.biHeight = -h;
        info.bmiHeader.biPlanes = 1;
        info.bmiHeader.biBitCount = 32;
        unsafe {
            let dc = CreateCompatibleDC(null_mut());
            assert!(!dc.is_null());
            let mut bits = null_mut();
            let bitmap = CreateDIBSection(dc, &info, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
            assert!(!bitmap.is_null());
            let previo = SelectObject(dc, bitmap);
            SetBkMode(dc, TRANSPARENT as i32);
            let pixels = |cfg: &Config, id: &str| {
                let n = (w * h) as usize;
                let data = bits.cast::<u32>();
                data.write_bytes(0, n);
                vista_previa(dc, c, cfg, id);
                GdiFlush();
                let px = std::slice::from_raw_parts(data, n);
                assert!(px.iter().any(|&v| v != 0));
                assert!(px
                    .iter()
                    .enumerate()
                    .all(|(i, &v)| v == 0 || c.contiene(i as i32 % w, i as i32 / w)));
                px.to_vec()
            };
            for id in [LISTA, AVISOS] {
                let mut cfg = Config::default();
                if id == LISTA {
                    ajustar(&mut cfg, LISTA, "rescale", 1);
                    ajustar(&mut cfg, LISTA, "scale", 200);
                    ajustar(&mut cfg, LISTA, "custom", 1);
                    cfg.visuales.set_texto(LISTA, "text", &"A".repeat(192));
                } else {
                    ajustar(&mut cfg, AVISOS, "size", 20);
                }
                let normal = pixels(&cfg, id);
                ajustar(
                    &mut cfg,
                    id,
                    if id == AVISOS {
                        "accent"
                    } else {
                        "custom_color"
                    },
                    4,
                );
                let color = pixels(&cfg, id);
                assert!(normal != color);
                ajustar(&mut cfg, id, "background", 0);
                let sin_fondo = pixels(&cfg, id);
                assert!(sin_fondo != color);
                ajustar(&mut cfg, id, "shadow", 1);
                assert!(pixels(&cfg, id) != sin_fondo);
            }
            let mut cfg = Config::default();
            let mut anterior = pixels(&cfg, TECLAS);
            for (clave, valor) in [
                ("key_style", 1),
                ("mouse_style", 1),
                ("space", 0),
                ("color", 2),
                ("pressed_color", 5),
                ("cps_only", 1),
            ] {
                ajustar(&mut cfg, TECLAS, clave, valor);
                let actual = pixels(&cfg, TECLAS);
                assert!(anterior != actual, "{clave}");
                anterior = actual;
            }
            ajustar(&mut cfg, TECLAS, "mouse_style", 0);
            assert!(anterior == pixels(&cfg, TECLAS));
            SelectObject(dc, previo);
            DeleteObject(bitmap);
            DeleteDC(dc);
        }
    }

    #[test]
    fn el_hud_por_defecto_queda_en_las_esquinas() {
        let cfg = Config::default();
        let layout = layout_hud(1280, 720, &cfg);
        assert_eq!((layout.watermark.l, layout.watermark.t), (14, 14));
        assert_eq!(layout.arraylist.r, 1280 - 14);
        assert_eq!(layout.arraylist.t, 14);
        assert_eq!(layout.keystrokes.l, 14);
        assert_eq!(layout.keystrokes.b, 720 - 14);
        assert!(layout.arraylist.contiene(1260, 20));
        assert!(layout.keystrokes.contiene(30, 650));
        assert!(layout.watermark.contiene(30, 30));
    }

    #[test]
    fn mover_hud_cambia_solo_el_elemento_y_respeta_limites() {
        let mut cfg = Config::default();
        assert!(mover_hud(
            &mut cfg,
            ElementoHud::Keystrokes,
            300,
            200,
            1280,
            720
        ));
        assert_eq!(cfg.pos_keystrokes, Posicion { x: 300, y: 200 });
        assert_eq!(cfg.pos_watermark, Posicion::AUTO);
        assert!(!mover_hud(
            &mut cfg,
            ElementoHud::Keystrokes,
            300,
            200,
            1280,
            720
        ));
        assert!(mover_hud(
            &mut cfg,
            ElementoHud::Keystrokes,
            -50,
            9999,
            1280,
            720
        ));
        assert_eq!(
            cfg.pos_keystrokes,
            Posicion {
                x: 0,
                y: 720 - ALTO_KEYSTROKES
            }
        );
        let layout = layout_hud(1280, 720, &cfg);
        assert_eq!(layout.keystrokes.l, 0);
        assert_eq!(layout.keystrokes.b, 720);
    }

    #[test]
    fn el_hud_bajo_el_cursor_prioriza_keystrokes_y_respeta_activos() {
        let mut cfg = Config::default();
        assert_eq!(
            hud_bajo_cursor(1280, 720, &cfg, 30, 650),
            Some(ElementoHud::Keystrokes)
        );
        assert_eq!(
            hud_bajo_cursor(1280, 720, &cfg, 1200, 20),
            Some(ElementoHud::ArrayList)
        );
        assert_eq!(
            hud_bajo_cursor(1280, 720, &cfg, 30, 30),
            Some(ElementoHud::Watermark)
        );
        assert_eq!(hud_bajo_cursor(1280, 720, &cfg, 640, 360), None);
        cfg.keystrokes = false;
        assert_eq!(hud_bajo_cursor(1280, 720, &cfg, 30, 650), None);
    }

    #[test]
    fn el_arraylist_incluye_modulos_activos_y_se_limita_a_la_pantalla() {
        let mut cfg = Config::default();
        assert_eq!(elementos_arraylist(&cfg), ["watermark", "keystrokes"]);
        cfg.alternar_modulo(crate::modules::indice_por_id("auto_clicker").unwrap());
        cfg.alternar_modulo(crate::modules::indice_por_id("debug").unwrap());
        cfg.alternar_modulo(crate::modules::indice_por_id("reach").unwrap());
        let items = elementos_arraylist(&cfg);
        assert_eq!(items.len(), 4);
        assert!(items.contains(&"auto clicker".to_string()));
        assert!(items.contains(&"debug".to_string()));
        assert!(!items.contains(&"reach".to_string()));
        for i in 0..MODULOS.len() {
            cfg.modulos[i] = true;
        }
        let layout = layout_hud(800, 108, &cfg);
        assert!(layout.arraylist.b <= 108);
        assert!(layout.items.len() < elementos_arraylist(&cfg).len());
    }

    #[test]
    fn lista_vacia_sin_marca_de_relleno_y_con_area_para_moverla() {
        let cfg = Config {
            watermark: false,
            keystrokes: false,
            ..Config::default()
        };
        let layout = layout_hud(854, 480, &cfg);
        assert!(layout.items.is_empty());
        assert_eq!(layout.arraylist.alto(), ALTO_ITEM_ARRAYLIST);
    }
}
