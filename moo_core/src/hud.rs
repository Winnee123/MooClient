//! HUD movible: Watermark, ArrayList y Keystrokes.

use crate::{
    config::{Config, Posicion},
    grafico::{
        contorno, crear_fuente, escribir, mezclar_ref, pintar_circulo, pintar_relleno, rgb, tema,
        Caja, Tema,
    },
    modules::MODULOS,
};
use windows_sys::Win32::{
    Graphics::Gdi::{DT_CENTER, DT_LEFT, DT_RIGHT, FW_NORMAL, FW_SEMIBOLD, HDC, HFONT},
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
    pub items: Vec<String>,
}

/// Solo elementos del HUD y módulos activos.
pub fn elementos_arraylist(cfg: &Config) -> Vec<String> {
    let mut items = Vec::new();
    let incluir = cfg.visuales.on("mod_overlay", "hud");
    if incluir && cfg.watermark {
        items.push("watermark".to_string());
    }
    if incluir && cfg.keystrokes {
        items.push("keystrokes".to_string());
    }
    for (i, modulo) in MODULOS.iter().enumerate() {
        if modulo.id != "mod_overlay" && cfg.modulo_activo(i) {
            items.push(modulo.nombre.to_string());
        }
    }
    if cfg.visuales.on("mod_overlay", "order") {
        items.sort_unstable();
    }
    items.truncate(cfg.visuales.get("mod_overlay", "limit") as usize);
    items
}

fn filas_arraylist_visibles(cfg: &Config, h: i32) -> usize {
    let total = elementos_arraylist(cfg).len();
    let paso = ALTO_ITEM_ARRAYLIST + SEPARACION_ARRAYLIST;
    let maximas = ((h - 20).max(paso) / paso) as usize;
    total.min(maximas.max(1))
}

fn alto_arraylist(cfg: &Config, h: i32) -> i32 {
    // El editor necesita un área de arrastre incluso con la lista vacía.
    let filas = filas_arraylist_visibles(cfg, h).max(1) as i32;
    filas * (ALTO_ITEM_ARRAYLIST + SEPARACION_ARRAYLIST) - SEPARACION_ARRAYLIST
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
    let arraylist = caja_elemento(
        cfg,
        ElementoHud::ArrayList,
        w,
        h,
        ANCHO_ARRAYLIST,
        alto_arraylist(cfg, h),
        w - MARGEN - ANCHO_ARRAYLIST,
        MARGEN,
    );
    let keystrokes = caja_elemento(
        cfg,
        ElementoHud::Keystrokes,
        w,
        h,
        ANCHO_KEYSTROKES,
        ALTO_KEYSTROKES,
        MARGEN,
        h - MARGEN - ALTO_KEYSTROKES,
    );
    let mut items = elementos_arraylist(cfg);
    items.truncate(filas_arraylist_visibles(cfg, h));
    HudLayout {
        watermark,
        arraylist,
        keystrokes,
        debug: caja_elemento(
            cfg,
            ElementoHud::Debug,
            w,
            h,
            168,
            30,
            MARGEN,
            MARGEN + ALTO_WATERMARK + 6,
        ),
        aviso: caja_elemento(
            cfg,
            ElementoHud::Notifications,
            w,
            h,
            248,
            34,
            w - 248 - MARGEN,
            h - 34 - MARGEN,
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
    let (ancho, alto) = match elemento {
        ElementoHud::Watermark => (ANCHO_WATERMARK, ALTO_WATERMARK),
        ElementoHud::ArrayList => (ANCHO_ARRAYLIST, alto_arraylist(cfg, h)),
        ElementoHud::Keystrokes => (ANCHO_KEYSTROKES, ALTO_KEYSTROKES),
        ElementoHud::Debug => (168, 30),
        ElementoHud::Notifications => (248, 34),
    };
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

/// Devuelve el elemento del HUD bajo el cursor (solo elementos activos).
pub fn hud_bajo_cursor(w: i32, h: i32, cfg: &Config, x: i32, y: i32) -> Option<ElementoHud> {
    let layout = layout_hud(w, h, cfg);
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
            semibold: unsafe { crear_fuente(15, FW_SEMIBOLD, "Segoe UI Semibold") },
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
        pintar_relleno(hdc, caja, 11, tema.fondo, tema.borde_suave, 1);
        let barra = Caja::nueva(caja.l + 9, caja.b - 4, caja.r - 9, caja.b - 2);
        pintar_relleno(hdc, barra, 1, rgb(234, 157, 181), rgb(234, 157, 181), 1);
        pintar_relleno(
            hdc,
            Caja::nueva(caja.l + 8, caja.t + 7, caja.l + 38, caja.t + 37),
            9,
            rgb(249, 244, 233),
            rgb(249, 244, 233),
            1,
        );
        escribir(
            hdc,
            "mooclient",
            Caja::nueva(caja.l + 47, caja.t, caja.r - 46, caja.b - 3),
            fuentes.semibold,
            tema.texto,
            DT_LEFT,
        );
        escribir(
            hdc,
            "1.8.9",
            Caja::nueva(caja.r - 44, caja.t, caja.r - 12, caja.b - 2),
            fuentes.mini,
            tema.texto_dim,
            DT_RIGHT,
        );
    }
}

unsafe fn dibujar_arraylist(
    hdc: HDC,
    caja: Caja,
    items: &[String],
    tema: &Tema,
    fuentes: &FuentesHud,
) {
    let paso = ALTO_ITEM_ARRAYLIST + SEPARACION_ARRAYLIST;
    for (i, item) in items.iter().enumerate() {
        let y = caja.t + i as i32 * paso;
        let fila = Caja::nueva(caja.l, y, caja.r, y + ALTO_ITEM_ARRAYLIST);
        unsafe {
            pintar_relleno(hdc, fila, 8, tema.fondo, tema.borde_suave, 1);
            pintar_circulo(hdc, fila.l + 12, fila.t + 12, 3, tema.acento, tema.acento);
            let linea = Caja::nueva(fila.r - 3, fila.t + 5, fila.r - 1, fila.b - 5);
            pintar_relleno(hdc, linea, 1, tema.acento, tema.acento, 1);
            escribir(
                hdc,
                item,
                Caja::nueva(fila.l + 23, fila.t, fila.r - 10, fila.b),
                fuentes.chico,
                tema.texto,
                DT_RIGHT,
            );
        }
    }
}

unsafe fn dibujar_keystrokes(
    hdc: HDC,
    caja: Caja,
    tema: &Tema,
    fuentes: &FuentesHud,
    cps: [usize; 2],
) {
    let dibujar = |tecla: Caja, etiqueta: &str, pulsada: bool| unsafe {
        let (fondo, borde, color) = if pulsada {
            (rgb(234, 157, 181), rgb(249, 224, 231), rgb(35, 37, 34))
        } else {
            (tema.fondo2, tema.borde_suave, tema.texto)
        };
        pintar_relleno(hdc, tecla, 6, fondo, borde, 1);
        escribir(hdc, etiqueta, tecla, fuentes.mini, color, DT_CENTER);
    };
    let k = 34;
    let g = 4;
    let x0 = caja.l;
    let y0 = caja.t;
    let w_pulsada = tecla_pulsada(VK_W);
    let a_pulsada = tecla_pulsada(VK_A);
    let s_pulsada = tecla_pulsada(VK_S);
    let d_pulsada = tecla_pulsada(VK_D);
    let espacio_pulsado = tecla_pulsada(VK_SPACE);
    let clic_izq = tecla_pulsada(VK_LBUTTON);
    let clic_der = tecla_pulsada(VK_RBUTTON);
    dibujar(
        Caja::nueva(x0 + k + g, y0, x0 + 2 * k + g, y0 + k),
        "w",
        w_pulsada,
    );
    for (i, (letra, activa)) in [("a", a_pulsada), ("s", s_pulsada), ("d", d_pulsada)]
        .into_iter()
        .enumerate()
    {
        let x = x0 + i as i32 * (k + g);
        dibujar(
            Caja::nueva(x, y0 + k + g, x + k, y0 + 2 * k + g),
            letra,
            activa,
        );
    }
    // Ratón: LMB/RMB se muestran compactos en la fila inferior izquierda.
    let ancho_raton = (ANCHO_KEYSTROKES - g) / 2;
    let y_raton = y0 + 2 * (k + g);
    dibujar(
        Caja::nueva(x0, y_raton, x0 + ancho_raton, y_raton + 14),
        &format!("l · {}", cps[0]),
        clic_izq,
    );
    dibujar(
        Caja::nueva(
            x0 + ancho_raton + g,
            y_raton,
            x0 + ANCHO_KEYSTROKES,
            y_raton + 14,
        ),
        &format!("r · {}", cps[1]),
        clic_der,
    );
    dibujar(
        Caja::nueva(
            x0,
            y_raton + 14 + g,
            x0 + ANCHO_KEYSTROKES,
            y_raton + 14 + g + 20,
        ),
        "space",
        espacio_pulsado,
    );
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
    if cfg.arraylist && se_ve(layout.arraylist) {
        let mut lista = tema;
        lista.acento = cfg.visuales.color("mod_overlay", tema.acento);
        unsafe { dibujar_arraylist(hdc, layout.arraylist, &layout.items, &lista, fuentes) };
    }
    if cfg.keystrokes && se_ve(layout.keystrokes) {
        unsafe { dibujar_keystrokes(hdc, layout.keystrokes, &tema, fuentes, cps) };
    }

    if cfg.activo("debug") && se_ve(layout.debug) {
        let label = format!("cps   {} / {}   ·   {} × {}", cps[0], cps[1], w, h);
        unsafe { etiqueta(hdc, layout.debug, &label, &tema) };
    }
    if let Some(label) = aviso.or_else(|| {
        (editable && panel.is_none() && cfg.activo("notifications")).then_some("notifications")
    }) {
        if se_ve(layout.aviso) {
            let mut notificacion = tema;
            notificacion.texto = cfg.visuales.color("notifications", tema.acento);
            unsafe { etiqueta(hdc, layout.aviso, label, &notificacion) };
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

pub unsafe fn vista_previa(hdc: HDC, c: Caja, cfg: &Config, id: &str) {
    let mut t = tema(cfg.acento);
    let centro = (c.t + c.b) / 2;
    if id == "notifications" {
        t.texto = cfg.visuales.color(id, t.acento);
        etiqueta(
            hdc,
            Caja::nueva(c.l + 8, centro - 17, c.r - 8, centro + 17),
            "fullbright · enabled",
            &t,
        );
    } else {
        t.acento = cfg.visuales.color(id, t.acento);
        let mut rows = if cfg.visuales.on(id, "hud") {
            vec!["watermark".to_string()]
        } else {
            Vec::new()
        };
        rows.extend(["player esp".to_owned(), "fullbright".to_owned()]);
        if cfg.visuales.on(id, "order") {
            rows.sort_unstable();
        }
        rows.truncate(cfg.visuales.get(id, "limit") as usize);
        let y = centro - rows.len() as i32 * 13;
        dibujar_arraylist(
            hdc,
            Caja::nueva(c.l + 14, y, c.r - 14, c.b),
            &rows,
            &t,
            fuentes_hud(),
        );
    }
}

pub unsafe fn etiqueta(hdc: HDC, caja: Caja, label: &str, tema: &Tema) {
    unsafe {
        pintar_relleno(hdc, caja, 8, tema.fondo2, tema.borde, 1);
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
