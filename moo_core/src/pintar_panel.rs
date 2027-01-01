//! Controles GDI del ClickGUI. Las ilustraciones de vaca se componen con ImGui.

use crate::{
    config::{
        nombre_tecla_auto_clicker, ActivacionAutoClicker, Config, CpsAutoClicker, ModoAim,
        PatronClic, CPS_MAXIMO, CPS_MINIMO, PALETA,
    },
    estado::Estado,
    grafico::{
        caja_interruptor, crear_fuente, escribir, mezclar_ref, pintar_circulo, pintar_interruptor,
        pintar_relleno, rgb, superficie, tema_panel, titulo, Caja, Tema,
    },
    modules::{Categoria, MODULOS},
    panel::{
        layout_hud_pagina, layout_modulos_pagina, layout_panel, Hover, HudPagina, ModulosPagina,
        NOMBRES_HUD, RANGOS_AIM, RANGOS_JUMP_RESET,
    },
};
use std::{cell::RefCell, ptr::null_mut};
use windows_sys::Win32::Graphics::Gdi::{
    CreateCompatibleDC, CreateDIBSection, DeleteDC, DeleteObject, DrawTextW, IntersectClipRect,
    RestoreDC, SaveDC, SelectObject, SetBkMode, SetGraphicsMode, SetStretchBltMode, SetTextColor,
    SetWorldTransform, StretchBlt, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS, DT_CENTER,
    DT_END_ELLIPSIS, DT_LEFT, DT_NOPREFIX, DT_RIGHT, DT_WORDBREAK, FW_NORMAL, FW_SEMIBOLD,
    GM_ADVANCED, HALFTONE, HBITMAP, HDC, HFONT, HGDIOBJ, SRCCOPY, TRANSPARENT, XFORM,
};

const ESCALA_PANEL: i32 = 2;

struct BufferPanel {
    dc: HDC,
    bitmap: HBITMAP,
    anterior: HGDIOBJ,
    bits: *mut u8,
    ancho: i32,
    alto: i32,
}

impl BufferPanel {
    unsafe fn crear(destino: HDC, ancho: i32, alto: i32) -> Option<Self> {
        let mut buffer = Self {
            dc: unsafe { CreateCompatibleDC(destino) },
            bitmap: null_mut(),
            anterior: null_mut(),
            bits: null_mut(),
            ancho,
            alto,
        };
        if buffer.dc.is_null() {
            return None;
        }
        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: ancho,
                biHeight: -alto,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut bits = null_mut();
        buffer.bitmap =
            unsafe { CreateDIBSection(destino, &info, DIB_RGB_COLORS, &mut bits, null_mut(), 0) };
        buffer.bits = bits.cast();
        if buffer.bitmap.is_null() || buffer.bits.is_null() {
            return None;
        }
        buffer.anterior = unsafe { SelectObject(buffer.dc, buffer.bitmap) };
        if buffer.anterior.is_null() || unsafe { SetGraphicsMode(buffer.dc, GM_ADVANCED) } == 0 {
            return None;
        }
        unsafe { SetBkMode(buffer.dc, TRANSPARENT as i32) };
        Some(buffer)
    }

    unsafe fn limpiar(&mut self) {
        let longitud = self.ancho as usize * self.alto as usize * 4;
        let pixels = unsafe { std::slice::from_raw_parts_mut(self.bits, longitud) };
        // El fondo del menú es opaco; el margen alrededor de la tarjeta
        // conserva ese mismo color y evita halos al reducir el bitmap.
        for pixel in pixels.chunks_exact_mut(4) {
            pixel.copy_from_slice(&[14, 9, 10, 0]);
        }
    }
}

impl Drop for BufferPanel {
    fn drop(&mut self) {
        unsafe {
            if !self.anterior.is_null() {
                SelectObject(self.dc, self.anterior);
            }
            if !self.bitmap.is_null() {
                DeleteObject(self.bitmap);
            }
            if !self.dc.is_null() {
                DeleteDC(self.dc);
            }
        }
    }
}

thread_local! {
    static BUFFER_PANEL: RefCell<Option<BufferPanel>> = const { RefCell::new(None) };
}

struct FuentesPanel {
    titulo: HFONT,
    valor: HFONT,
    flecha: HFONT,
    simbolo: HFONT,
    sub: HFONT,
    tab: HFONT,
    mini: HFONT,
    fila: HFONT,
}

impl FuentesPanel {
    unsafe fn crear() -> Self {
        Self {
            valor: unsafe { crear_fuente(34, FW_SEMIBOLD, "Segoe UI Semibold") },
            simbolo: unsafe { crear_fuente(16, FW_NORMAL, "Segoe MDL2 Assets") },
            flecha: unsafe { crear_fuente(27, FW_NORMAL, "Segoe UI") },
            titulo: unsafe { crear_fuente(19, FW_SEMIBOLD, "Segoe UI Semibold") },
            sub: unsafe { crear_fuente(14, FW_NORMAL, "Segoe UI") },
            tab: unsafe { crear_fuente(14, FW_SEMIBOLD, "Segoe UI Semibold") },
            mini: unsafe { crear_fuente(13, FW_SEMIBOLD, "Segoe UI Semibold") },
            fila: unsafe { crear_fuente(15, FW_SEMIBOLD, "Segoe UI Semibold") },
        }
    }
}

unsafe impl Send for FuentesPanel {}
unsafe impl Sync for FuentesPanel {}

fn fuentes_panel() -> &'static FuentesPanel {
    static FUENTES: std::sync::OnceLock<FuentesPanel> = std::sync::OnceLock::new();
    FUENTES.get_or_init(|| unsafe { FuentesPanel::crear() })
}

pub unsafe fn pintar_panel(hdc: HDC, w: i32, h: i32, st: &Estado, perfil: Option<&str>) {
    let panel = layout_panel(w, h).panel;
    let zona = Caja::nueva(
        (panel.l - 8).max(0),
        (panel.t - 8).max(0),
        (panel.r + 8).min(w),
        (panel.b + 8).min(h),
    );
    let (ancho, alto) = (zona.ancho() * ESCALA_PANEL, zona.alto() * ESCALA_PANEL);
    if ancho > 0 && alto > 0 {
        let suavizado = BUFFER_PANEL.with(|cache| {
            let mut cache = cache.borrow_mut();
            if cache
                .as_ref()
                .is_none_or(|b| b.ancho != ancho || b.alto != alto)
            {
                *cache = unsafe { BufferPanel::crear(hdc, ancho, alto) };
            }
            let Some(buffer) = cache.as_mut() else {
                return false;
            };
            unsafe { buffer.limpiar() };
            let transformacion = XFORM {
                eM11: ESCALA_PANEL as f32,
                eM22: ESCALA_PANEL as f32,
                eDx: -(zona.l * ESCALA_PANEL) as f32,
                eDy: -(zona.t * ESCALA_PANEL) as f32,
                ..Default::default()
            };
            if unsafe { SetWorldTransform(buffer.dc, &transformacion) } == 0 {
                return false;
            }
            unsafe {
                pintar_panel_directo(buffer.dc, w, h, st, perfil);
            }
            let identidad = XFORM {
                eM11: 1.0,
                eM22: 1.0,
                ..Default::default()
            };
            unsafe { SetWorldTransform(buffer.dc, &identidad) };
            let anterior = unsafe { SetStretchBltMode(hdc, HALFTONE) };
            let ok = unsafe {
                StretchBlt(
                    hdc,
                    zona.l,
                    zona.t,
                    zona.ancho(),
                    zona.alto(),
                    buffer.dc,
                    0,
                    0,
                    ancho,
                    alto,
                    SRCCOPY,
                ) != 0
            };
            if anterior != 0 {
                unsafe { SetStretchBltMode(hdc, anterior) };
            }
            ok
        });
        if suavizado {
            return;
        }
    }
    unsafe { pintar_panel_directo(hdc, w, h, st, perfil) };
}

unsafe fn pintar_panel_directo(hdc: HDC, w: i32, h: i32, st: &Estado, perfil: Option<&str>) {
    let tema = tema_panel();
    let lp = layout_panel(w, h);
    let fuentes = fuentes_panel();

    let p = lp.panel;
    let cfg = &st.config;
    let pestana = st.pestana;
    let hover = st.hover;
    let seleccion = st.modulo_seleccionado;
    let scroll = st.scroll;
    let sombra = Caja::nueva(p.l + 2, p.t + 6, p.r + 2, p.b + 6);
    unsafe {
        pintar_relleno(hdc, sombra, 20, rgb(7, 6, 10), rgb(7, 6, 10), 1);
        superficie(hdc, p, 19, rgb(25, 29, 43), tema.fondo, tema.borde);
        escribir(
            hdc,
            "MooClient",
            lp.titulo,
            fuentes.titulo,
            tema.texto,
            DT_LEFT,
        );
        if hover == Some(Hover::Cerrar) {
            plano(hdc, lp.cerrar, 7, rgb(67, 43, 54));
        }
        escribir(
            hdc,
            "×",
            lp.cerrar,
            fuentes.titulo,
            if hover == Some(Hover::Cerrar) {
                tema.acento
            } else {
                tema.texto_dim
            },
            DT_CENTER,
        );
        for (i, &caja) in lp.pestanas.iter().enumerate() {
            let categoria = Categoria::TODAS[i];
            let activa = categoria == pestana;
            let encima = hover == Some(Hover::Pestana(i));
            let nombre = if caja.ancho() < 52 {
                ["HUD", "PvP", "Vis", "Mov", "Blk", "Ply", "More"][i]
            } else {
                [
                    "HUD", "Combat", "Visuals", "Move", "Blocks", "Player", "Others",
                ][i]
            };
            if encima || activa {
                let tab = Caja::nueva(caja.l, caja.t + 3, caja.r, caja.b - 3);
                if activa {
                    superficie(
                        hdc,
                        tab,
                        9,
                        rgb(75, 48, 68),
                        rgb(55, 37, 54),
                        rgb(111, 66, 90),
                    );
                } else {
                    plano(hdc, tab, 9, tema.borde_suave);
                }
            }
            let fuente = if caja.ancho() < 58 {
                fuentes.mini
            } else {
                fuentes.tab
            };
            escribir(
                hdc,
                nombre,
                caja,
                fuente,
                if activa {
                    tema.acento_claro
                } else if encima {
                    tema.texto
                } else {
                    tema.texto_dim
                },
                DT_CENTER,
            );
        }
        let linea = lp.pestanas[0].b + if p.ancho() < 650 { 3 } else { 9 };
        plano(
            hdc,
            Caja::nueva(p.l + 1, linea, p.r - 1, linea + 1),
            0,
            tema.borde_suave,
        );
        let clip_anterior = SaveDC(hdc);
        if clip_anterior != 0 {
            IntersectClipRect(
                hdc,
                lp.contenido.l,
                lp.contenido.t,
                lp.contenido.r,
                lp.contenido.b,
            );
        }
        if pestana == Categoria::Hud {
            let hp = layout_hud_pagina(&lp, scroll);
            pintar_pagina_hud(hdc, &hp, cfg, hover, &tema, fuentes, scroll);
        } else {
            let mp = layout_modulos_pagina(&lp, pestana, scroll, seleccion, cfg, st.ritmo);
            if let Some(i) = seleccion.filter(|_| mp.detalles.ancho() > 0) {
                pintar_detalle(hdc, &mp, st, i, &tema, fuentes);
            } else {
                pintar_pagina_modulos(hdc, &mp, cfg, hover, &tema, fuentes, perfil, scroll);
            }
        }
        if clip_anterior != 0 {
            RestoreDC(hdc, clip_anterior);
        }
    }
}

unsafe fn plano(dc: HDC, caja: Caja, radio: i32, color: u32) {
    if caja.ancho() > 0 && caja.alto() > 0 {
        unsafe { pintar_relleno(dc, caja, radio, color, color, 1) }
    }
}

unsafe fn boton(
    hdc: HDC,
    caja: Caja,
    texto: &str,
    destacado: bool,
    encima: bool,
    habilitado: bool,
    tema: &Tema,
) {
    let (fondo, borde, color) = if !habilitado {
        (rgb(42, 41, 38), rgb(55, 52, 48), rgb(140, 134, 125))
    } else if destacado {
        (
            if encima {
                rgb(106, 65, 81)
            } else {
                rgb(82, 53, 65)
            },
            rgb(157, 99, 122),
            rgb(255, 230, 238),
        )
    } else if encima {
        (tema.borde_suave, tema.borde, tema.texto)
    } else {
        (tema.fondo2, tema.borde_suave, tema.texto)
    };
    unsafe {
        superficie(
            hdc,
            caja,
            8,
            mezclar_ref(fondo, tema.texto, 13),
            fondo,
            borde,
        );
        escribir(
            hdc,
            texto,
            Caja::nueva(caja.l + 6, caja.t, caja.r - 6, caja.b),
            fuentes_panel().tab,
            color,
            DT_CENTER | DT_END_ELLIPSIS,
        );
    }
}

unsafe fn pista_slider(hdc: HDC, pista: Caja, proporcion: f32, encima: bool, tema: &Tema) {
    let x = pista.l + (proporcion.clamp(0., 1.) * pista.ancho() as f32).round() as i32;
    let cy = (pista.t + pista.b) / 2;
    let carril = Caja::nueva(pista.l, cy - 2, pista.r, cy + 2);
    unsafe {
        pintar_relleno(hdc, carril, 3, rgb(66, 62, 74), rgb(66, 62, 74), 1);
        if x > pista.l {
            let relleno = Caja::nueva(pista.l, cy - 2, x, cy + 2);
            pintar_relleno(hdc, relleno, 3, tema.acento, tema.acento, 1);
        }
        pintar_circulo(
            hdc,
            x,
            cy,
            if encima { 7 } else { 5 },
            tema.texto,
            tema.acento,
        );
    }
}

unsafe fn pintar_scrollbar(hdc: HDC, area: Caja, max_scroll: usize, scroll: usize, tema: &Tema) {
    if max_scroll == 0 || area.alto() <= 24 {
        return;
    }
    let alto_pista = area.alto() - 8;
    let alto_total = area.alto() + max_scroll as i32;
    let alto_pulgar = ((alto_pista as i64 * area.alto() as i64) / alto_total as i64)
        .clamp(24.min(alto_pista) as i64, alto_pista as i64) as i32;
    let recorrido = alto_pista - alto_pulgar;
    let y_pulgar = area.t
        + 4
        + ((scroll.min(max_scroll) as i64 * recorrido as i64) / max_scroll as i64) as i32;
    let x = area.r - 5;
    unsafe {
        pintar_relleno(
            hdc,
            Caja::nueva(x, area.t + 4, x + 3, area.b - 4),
            2,
            rgb(47, 43, 53),
            rgb(47, 43, 53),
            1,
        );
        pintar_relleno(
            hdc,
            Caja::nueva(x, y_pulgar, x + 3, y_pulgar + alto_pulgar),
            2,
            rgb(164, 111, 130),
            rgb(164, 111, 130),
            1,
        );
    }
}

unsafe fn pintar_pagina_hud(
    hdc: HDC,
    hp: &HudPagina,
    cfg: &Config,
    hover: Option<Hover>,
    tema: &Tema,
    fuentes: &FuentesPanel,
    scroll: usize,
) {
    let clip_lista = unsafe { SaveDC(hdc) };
    if clip_lista != 0 {
        unsafe {
            IntersectClipRect(
                hdc,
                hp.area_lista.l,
                hp.area_lista.t,
                hp.area_lista.r,
                hp.area_lista.b,
            );
        }
    }
    crate::hud::escena(hdc, hp.previa, cfg);
    for i in 0..3 {
        let fila = hp.filas[i];
        let encima = matches!(hover, Some(Hover::FilaHud(j)) if j == i);
        let activo = cfg.activo_hud(i);
        let (fondo, borde) = if activo {
            (rgb(40, 33, 49), rgb(78, 53, 75))
        } else if encima {
            (rgb(51, 47, 58), rgb(65, 58, 74))
        } else {
            (tema.fondo2, tema.borde_suave)
        };
        unsafe {
            superficie(
                hdc,
                fila,
                9,
                mezclar_ref(fondo, tema.texto, 8),
                fondo,
                borde,
            );
            escribir(
                hdc,
                &titulo(NOMBRES_HUD[i]),
                Caja::nueva(fila.l + 50, fila.t, fila.r - 50, fila.b),
                fuentes.fila,
                tema.texto,
                DT_LEFT,
            );
            pintar_interruptor(hdc, caja_interruptor(fila), activo, tema);
        }
    }

    unsafe {
        boton(
            hdc,
            hp.editar,
            "Edit HUD",
            true,
            hover == Some(Hover::EditarHud),
            true,
            tema,
        );
        let texto = if hp.restablecer.ancho() < 119 {
            "Reset"
        } else {
            "Reset positions"
        };
        boton(
            hdc,
            hp.restablecer,
            texto,
            false,
            hover == Some(Hover::RestablecerHud),
            true,
            tema,
        );
        escribir(
            hdc,
            "HUD accent",
            hp.etiqueta,
            fuentes.tab,
            tema.acento,
            DT_LEFT,
        );
        escribir(
            hdc,
            &cfg.acento.hex().to_uppercase(),
            hp.etiqueta,
            fuentes.tab,
            tema.texto_dim,
            DT_RIGHT,
        );
    }

    for (i, (color, _nombre)) in PALETA.iter().enumerate() {
        let caja = hp.muestras[i];
        let encima = matches!(hover, Some(Hover::Muestra(j)) if j == i);
        let seleccionado = cfg.acento == *color;
        let borde = if seleccionado {
            rgb(245, 239, 228)
        } else if encima {
            tema.acento
        } else {
            tema.borde_suave
        };
        let grosor = if seleccionado { 2 } else { 1 };
        unsafe { pintar_relleno(hdc, caja, 7, color.colorref(), borde, grosor) };
    }

    for canal in 0..3u8 {
        let (fila, pista) = hp.sliders[canal as usize];
        let encima = matches!(hover, Some(Hover::Slider(c)) if c == canal);
        let color_texto = if encima { tema.texto } else { tema.texto_dim };
        let valor = match canal {
            0 => cfg.acento.r,
            1 => cfg.acento.g,
            _ => cfg.acento.b,
        };
        let etiqueta = ["R", "G", "B"][canal as usize];
        let mut canal_tema = *tema;
        canal_tema.acento =
            [rgb(255, 125, 148), rgb(104, 220, 161), rgb(108, 162, 255)][canal as usize];
        unsafe {
            escribir(
                hdc,
                etiqueta,
                Caja::nueva(fila.l, fila.t, pista.l - 2, fila.b),
                fuentes.tab,
                color_texto,
                DT_CENTER,
            );
            pista_slider(hdc, pista, valor as f32 / 255., encima, &canal_tema);
            escribir(
                hdc,
                &valor.to_string(),
                Caja::nueva(pista.r + 4, fila.t, fila.r, fila.b),
                fuentes.tab,
                color_texto,
                DT_RIGHT,
            );
        }
    }
    if clip_lista != 0 {
        unsafe { RestoreDC(hdc, clip_lista) };
    }
    unsafe { pintar_scrollbar(hdc, hp.area_lista, hp.max_scroll, scroll, tema) };
}

unsafe fn pintar_pagina_modulos(
    hdc: HDC,
    mp: &crate::panel::ModulosPagina,
    cfg: &Config,
    hover: Option<Hover>,
    tema: &Tema,
    fuentes: &FuentesPanel,
    perfil: Option<&str>,
    scroll: usize,
) {
    let clip_lista = unsafe { SaveDC(hdc) };
    if clip_lista != 0 {
        unsafe {
            IntersectClipRect(
                hdc,
                mp.area_lista.l,
                mp.area_lista.t,
                mp.area_lista.r,
                mp.area_lista.b,
            );
        }
    }
    for fila in &mp.filas {
        let Some(modulo) = MODULOS.get(fila.indice) else {
            continue;
        };
        let disponible = cfg.modulo_disponible(fila.indice);
        let accion = modulo.id == "gui";
        let activo = !accion && cfg.modulo_activo(fila.indice);
        let encima = matches!(hover, Some(Hover::Modulo(indice) | Hover::InterruptorModulo(indice)) if indice == fila.indice);
        let fondo = if activo {
            rgb(51, 34, 50)
        } else if disponible {
            tema.fondo2
        } else {
            rgb(21, 25, 36)
        };
        let borde = if encima {
            tema.borde
        } else if activo {
            rgb(107, 61, 85)
        } else {
            tema.borde_suave
        };
        let acento = if activo || encima {
            tema.acento
        } else if disponible {
            tema.texto_dim
        } else {
            rgb(119, 132, 154)
        };
        unsafe {
            superficie(
                hdc,
                fila.caja,
                9,
                mezclar_ref(
                    fondo,
                    tema.texto,
                    if encima {
                        19
                    } else {
                        if disponible {
                            7
                        } else {
                            2
                        }
                    },
                ),
                fondo,
                borde,
            );
            let Caja { l, t, r, b } = fila.caja;
            let icono = if cfg.visuales.fijados.contains(modulo.id) {
                "\u{e718}"
            } else {
                match modulo.id {
                    "gui" | "inv_walk" => "\u{e765}",
                    "player_esp" | "anti_bot" => "\u{e77b}",
                    "chest_esp" | "chest_stealer" => "\u{e7b8}",
                    "pointers" => "\u{e707}",
                    "name_tags" => "\u{e8ec}",
                    "trajectory" | "trajectories" => "\u{e7e6}",
                    "fullbright" => "\u{e706}",
                    "notifications" => "\u{ea8f}",
                    "mod_overlay" | "inv_manager" => "\u{e8fd}",
                    "item_esp" | "refill" => "\u{e7bf}",
                    "block_esp" | "fast_place" => "\u{e809}",
                    "indicators" | "ping_fix" => "\u{e9d9}",
                    "anti_debuff" | "safe_walk" => "\u{e72e}",
                    "friends" | "teams" => "\u{e716}",
                    "timer" | "no_jump_delay" | "no_hit_delay" | "no_use_delay" => "\u{e917}",
                    "auto_tool" | "fast_mine" => "\u{e90f}",
                    "auto_clicker" => "\u{e962}",
                    "aim_assist" => "\u{e7b3}",
                    "debug" => "\u{e943}",
                    "jump_reset" | "sprint" => "\u{e945}",
                    _ => "\u{e74c}",
                }
            };
            escribir(
                hdc,
                icono,
                Caja::nueva(l + 8, t, l + 36, b),
                fuentes.simbolo,
                acento,
                DT_CENTER,
            );
            let ajustes = disponible && !accion && fila.caja.ancho() > 252;
            if ajustes {
                escribir(
                    hdc,
                    "\u{e9e9}",
                    Caja::nueva(r - 79, t, r - 52, b),
                    fuentes.simbolo,
                    if encima {
                        tema.acento_claro
                    } else {
                        rgb(145, 157, 181)
                    },
                    DT_CENTER,
                );
            }
            escribir(
                hdc,
                &titulo(modulo.nombre),
                Caja::nueva(
                    fila.caja.l + 42,
                    fila.caja.t,
                    fila.caja.r
                        - if accion {
                            94
                        } else if disponible {
                            if ajustes {
                                80
                            } else {
                                52
                            }
                        } else {
                            85
                        },
                    fila.caja.b,
                ),
                fuentes.fila,
                if disponible || encima {
                    tema.texto
                } else {
                    rgb(149, 160, 183)
                },
                DT_LEFT | DT_END_ELLIPSIS,
            );
            if disponible && !accion {
                pintar_interruptor(hdc, caja_interruptor(fila.caja), activo, tema);
            } else {
                let (texto, color) = if accion {
                    ("Open HUD  ›", tema.acento)
                } else {
                    (
                        if modulo.requiere_puente() {
                            modulo.estado_puente()
                        } else {
                            "pending"
                        },
                        rgb(149, 160, 183),
                    )
                };
                let caja =
                    Caja::nueva(fila.caja.r - 92, fila.caja.t, fila.caja.r - 12, fila.caja.b);
                escribir(hdc, texto, caja, fuentes.tab, color, DT_RIGHT);
            }
        }
    }

    if clip_lista != 0 {
        unsafe { RestoreDC(hdc, clip_lista) };
    }
    unsafe { pintar_scrollbar(hdc, mp.area_lista, mp.max_scroll, scroll, tema) };
    if mp.perfil.ancho() > 0 {
        let nombre = perfil.map_or_else(|| "no profiles".to_owned(), |p| format!("{p}  ›"));
        unsafe {
            if perfil.is_none()
                && mp
                    .filas
                    .last()
                    .is_some_and(|fila| fila.caja.b + 30 <= mp.perfil.t)
            {
                escribir(
                    hdc,
                    r"%userprofile%\.slinky\profiles",
                    Caja::nueva(
                        mp.perfil.l,
                        mp.perfil.t - 28,
                        mp.importar.r,
                        mp.perfil.t - 6,
                    ),
                    fuentes.sub,
                    tema.texto_dim,
                    DT_LEFT | DT_END_ELLIPSIS,
                );
            }
            boton(
                hdc,
                mp.perfil,
                &nombre,
                false,
                hover == Some(Hover::Perfil),
                perfil.is_some(),
                tema,
            );
            boton(
                hdc,
                mp.importar,
                "import",
                true,
                hover == Some(Hover::Importar),
                perfil.is_some(),
                tema,
            );
        }
    }
}

/// El aro y las barras tienen los mismos puntos de inicio y fin.
fn fraccion(valor: u32, (min, max): (u32, u32)) -> f32 {
    (valor.clamp(min, max) - min) as f32 / (max - min) as f32
}

fn fraccion_cps(valor: u32) -> f32 {
    fraccion(valor, (CPS_MINIMO, CPS_MAXIMO))
}

pub fn aro_resumen(indice: usize, cfg: &Config) -> crate::cow::Aro {
    use crate::cow::Aro;
    match MODULOS[indice].id {
        "auto_clicker" if cfg.auto_clicker_cps_modo == CpsAutoClicker::Range => Aro::Rango {
            min: fraccion_cps(cfg.auto_clicker_min_cps),
            max: fraccion_cps(cfg.auto_clicker_max_cps),
        },
        "auto_clicker" => Aro::Valor(fraccion_cps(cfg.auto_clicker_cps)),
        "aim_assist" => Aro::Valor(fraccion(
            cfg.ajustes_aim(cfg.aim_modo).fov_grados,
            RANGOS_AIM[0],
        )),
        _ if cfg.modulo_activo(indice) => Aro::Valor(1.0),
        _ => Aro::Vacio,
    }
}

fn resumen(indice: usize, cfg: &Config) -> Option<(String, &'static str)> {
    let modulo = &MODULOS[indice];
    Some(match modulo.id {
        "auto_clicker" if cfg.auto_clicker_cps_modo == CpsAutoClicker::Range => (
            format!("{}–{}", cfg.auto_clicker_min_cps, cfg.auto_clicker_max_cps),
            "cps range",
        ),
        "auto_clicker" => (cfg.auto_clicker_cps.to_string(), "clicks per second"),
        "aim_assist" => (
            format!("{}°", cfg.ajustes_aim(cfg.aim_modo).fov_grados),
            "field of view",
        ),
        _ => return None,
    })
}

/// Un fondo común une las opciones mutuamente excluyentes. Las mismas
/// cajas de cada segmento se usan para pintar, hover y clic.
unsafe fn selector<const N: usize>(
    hdc: HDC,
    cajas: [Caja; N],
    nombres: [&str; N],
    elegido: usize,
    encima: Option<usize>,
    principal: bool,
    tema: &Tema,
) {
    let f = fuentes_panel();
    let c = Caja::nueva(cajas[0].l, cajas[0].t, cajas[N - 1].r, cajas[0].b);
    unsafe {
        plano(
            hdc,
            c,
            9,
            if principal {
                rgb(37, 35, 43)
            } else {
                rgb(35, 34, 41)
            },
        );
        for (i, caja) in cajas.into_iter().enumerate() {
            let activo = i == elegido;
            let hover = encima == Some(i);
            if activo || hover {
                let color = match (activo, principal) {
                    (true, true) => rgb(85, 48, 66),
                    (true, false) => rgb(63, 59, 71),
                    _ => rgb(48, 45, 55),
                };
                plano(
                    hdc,
                    Caja::nueva(caja.l + 2, caja.t + 2, caja.r - 2, caja.b - 2),
                    7,
                    color,
                );
            }
            let color = if activo && principal {
                tema.acento_claro
            } else if activo || hover {
                tema.texto
            } else {
                tema.texto_dim
            };
            escribir(
                hdc,
                nombres[i],
                caja,
                if caja.ancho() < 60 {
                    f.mini
                } else if principal {
                    f.fila
                } else {
                    f.tab
                },
                color,
                DT_CENTER,
            );
        }
    }
}

unsafe fn switch_ajuste(hdc: HDC, c: Caja, activo: bool, hover: bool, tema: &Tema) {
    let x = (c.l + c.r) / 2;
    let y = (c.t + c.b) / 2;
    unsafe {
        if hover {
            plano(
                hdc,
                Caja::nueva(x - 21, y - 12, x + 21, y + 12),
                12,
                tema.borde,
            );
        }
        pintar_interruptor(hdc, Caja::nueva(x - 18, y - 9, x + 18, y + 9), activo, tema);
    }
}

unsafe fn pintar_detalle(
    hdc: HDC,
    mp: &ModulosPagina,
    st: &Estado,
    i: usize,
    tema: &Tema,
    f: &FuentesPanel,
) {
    let cfg = &st.config;
    let m = &MODULOS[i];
    let hover = st.hover;
    let r = mp.resumen;
    let d = mp.detalles;
    let grande = mp.medallon.ancho() > 0;
    for (n, &c) in mp.preferencias.iter().enumerate() {
        if c.ancho() <= 0 {
            continue;
        }
        let marcado = match n {
            0 => cfg.visuales.fijados.contains(m.id),
            1 => !cfg.visuales.sin_lista.contains(m.id),
            2 => !cfg.visuales.sin_aviso.contains(m.id),
            _ => false,
        };
        let encima = hover == Some(Hover::Preferencia(n));
        let nombre = if c.ancho() >= 90 {
            ["Pin to top", "In HUD list", "Notify", "Reset"][n]
        } else {
            ["Pin", "List", "Notify", "Reset"][n]
        };
        let color = if marcado {
            tema.acento_claro
        } else {
            tema.texto_dim
        };
        let fondo = if marcado {
            rgb(56, 37, 55)
        } else {
            tema.fondo2
        };
        let borde = if encima {
            tema.acento
        } else if marcado {
            rgb(105, 64, 87)
        } else {
            tema.borde_suave
        };
        superficie(
            hdc,
            c,
            7,
            mezclar_ref(fondo, color, if encima { 24 } else { 8 }),
            fondo,
            borde,
        );
        let dot = n < 3 && c.ancho() >= 73;
        if dot {
            let tinta = if marcado { tema.acento } else { tema.borde };
            pintar_circulo(hdc, c.l + 12, (c.t + c.b) / 2, 3, tinta, tinta);
        }
        escribir(
            hdc,
            nombre,
            Caja::nueva(c.l + if dot { 11 } else { 0 }, c.t, c.r, c.b),
            f.mini,
            color,
            DT_CENTER | DT_END_ELLIPSIS,
        );
    }
    unsafe {
        if grande {
            let x = r.r + 19;
            plano(
                hdc,
                Caja::nueva(x, r.t + 2, x + 1, r.b - 4),
                0,
                tema.borde_suave,
            );
            if let Some((valor, unidad)) = resumen(i, cfg) {
                let y = (mp.medallon.b + r.b) / 2 - 4;
                escribir(
                    hdc,
                    &valor,
                    Caja::nueva(r.l, y - 29, r.r, y + 13),
                    f.valor,
                    tema.texto,
                    DT_CENTER,
                );
                escribir(
                    hdc,
                    unidad,
                    Caja::nueva(r.l, y + 12, r.r, y + 34),
                    f.sub,
                    tema.texto_dim,
                    DT_CENTER,
                );
            }
        }
        let back = mp.volver;
        let over = hover == Some(Hover::Volver);
        plano(
            hdc,
            back,
            10,
            if over { rgb(63, 49, 60) } else { tema.fondo2 },
        );
        escribir(
            hdc,
            "‹",
            Caja::nueva(back.l, back.t - 4, back.r, back.b - 1),
            f.flecha,
            if over { tema.acento } else { tema.texto },
            DT_CENTER,
        );
        let disponible = cfg.modulo_disponible(i);
        let limite = if m.id == "gui" {
            r.r
        } else if disponible {
            mp.interruptor.l
        } else if m.requiere_puente() {
            r.r - 75
        } else {
            r.r
        };
        let nombre = Caja::nueva(back.r + 10, r.t, limite - 3, back.b);
        escribir(
            hdc,
            &titulo(m.nombre),
            nombre,
            if nombre.ancho() < 134 || m.nombre.len() > 15 {
                f.fila
            } else {
                f.titulo
            },
            tema.texto,
            DT_LEFT | DT_END_ELLIPSIS,
        );
        if disponible && m.id != "gui" {
            switch_ajuste(
                hdc,
                mp.interruptor,
                cfg.modulo_activo(i),
                hover == Some(Hover::InterruptorModulo(i)),
                tema,
            );
        } else if m.requiere_puente() {
            escribir(
                hdc,
                m.estado_puente(),
                Caja::nueva(limite, r.t, r.r, back.b),
                f.mini,
                tema.texto_dim,
                DT_RIGHT,
            );
        }
        match m.id {
            "auto_clicker" => selector(
                hdc,
                mp.ritmo,
                ["clicking", "rhythm"],
                st.ritmo as usize,
                if let Some(Hover::Ritmo(b)) = hover {
                    Some(b as usize)
                } else {
                    None
                },
                true,
                tema,
            ),
            "aim_assist" => selector(
                hdc,
                mp.aim_modos,
                ["normal", "silent", "human"],
                ModoAim::TODOS
                    .iter()
                    .position(|modo| *modo == cfg.aim_modo)
                    .unwrap_or(0),
                if let Some(Hover::AimModo(k)) = hover {
                    Some(k)
                } else {
                    None
                },
                true,
                tema,
            ),
            "jump_reset" => {}
            _ if !mp.visuales.is_empty() => {
                if grande {
                    let key = match hover {
                        Some(Hover::Visual(n)) => crate::visuales::opciones(m.id)
                            .get(n)
                            .map_or("", |op| op.clave),
                        _ => "",
                    };
                    vista_previa_visual(hdc, mp, m, cfg, tema, f, key);
                }
            }
            _ => {
                let texto = m.detalle_estado();
                let mut rc = Caja::nueva(d.l, d.t + 9, d.r, d.b).rect();
                let anterior = SelectObject(hdc, f.sub);
                SetTextColor(hdc, tema.texto_dim);
                DrawTextW(
                    hdc,
                    crate::grafico::a_utf16(texto).as_ptr(),
                    -1,
                    &mut rc,
                    DT_LEFT | DT_WORDBREAK | DT_NOPREFIX,
                );
                SelectObject(hdc, anterior);
                return;
            }
        }
        // El título y los selectores no se desplazan junto con los controles.
        let a = mp.area_lista;
        let clip = SaveDC(hdc);
        if clip == 0 {
            return;
        }
        IntersectClipRect(hdc, a.l, a.t, a.r, a.b);
        if !mp.visuales.is_empty() {
            pintar_ajustes_visuales(hdc, mp, m.id, st, tema, f);
        } else if m.id == "auto_clicker" {
            pintar_ajustes_clic(hdc, mp, st, tema, f);
        } else if m.id == "jump_reset" {
            plano(hdc, mp.jump_reset_accuracy, 10, tema.fondo2);
            let ajustes = [
                ("chance", cfg.jump_reset_chance_pct, "%"),
                ("accuracy min", cfg.jump_reset_accuracy_min_pct, "%"),
                ("accuracy max", cfg.jump_reset_accuracy_max_pct, "%"),
                ("delay after hit", cfg.jump_reset_delay_ms, " ms"),
                ("delay timeout", cfg.jump_reset_max_wait_ms, " ms"),
            ];
            for (n, &pista) in mp.jump_reset_sliders.iter().enumerate() {
                let (etiqueta, valor, unidad) = ajustes[n];
                ajuste_numerico(
                    hdc,
                    pista,
                    etiqueta,
                    &valor_unidad(valor, unidad),
                    fraccion(valor, RANGOS_JUMP_RESET[n]),
                    hover == Some(Hover::JumpResetSlider(n)),
                    tema,
                );
            }
        } else {
            let v = cfg.ajustes_aim(cfg.aim_modo);
            let valores = [
                v.fov_grados,
                v.alcance_decimas,
                v.yaw_decimas,
                v.pitch_decimas,
                v.reaccion_ms,
                v.variacion_pct,
            ];
            let labels = [
                "field of view",
                "range",
                "horizontal speed",
                "vertical speed",
                "reaction time",
                "variation",
            ];
            for (n, &pista) in mp.aim_sliders.iter().enumerate() {
                if pista.ancho() == 0 {
                    continue;
                }
                let valor = valores[n];
                let texto = match n {
                    0 => format!("{valor}°"),
                    1 => format!("{:.1} blocks", valor as f32 / 10.),
                    2 | 3 => format!("{:.1}° / tick", valor as f32 / 10.),
                    4 => format!("{valor} ms"),
                    _ => format!("{valor}%"),
                };
                ajuste_numerico(
                    hdc,
                    pista,
                    labels[n],
                    &texto,
                    fraccion(valor, RANGOS_AIM[n]),
                    hover == Some(Hover::AimSlider(n)),
                    tema,
                );
            }
        }
        RestoreDC(hdc, clip);
        pintar_scrollbar(hdc, a, mp.max_scroll, st.scroll, tema);
    }
}

unsafe fn vista_previa_visual(
    hdc: HDC,
    mp: &ModulosPagina,
    m: &crate::modules::Modulo,
    cfg: &Config,
    tema: &Tema,
    f: &FuentesPanel,
    key: &str,
) {
    use windows_sys::Win32::Graphics::Gdi::{ModifyWorldTransform, MWT_LEFTMULTIPLY};
    let r = mp.resumen;
    let id = m.id;
    let c = Caja::nueva(r.l + 2, r.t + 68, r.r - 2, (r.b - 60).min(r.t + 266));
    let visual = crate::grafico::tema(cfg.acento);
    let general = crate::modules::extension(id) & crate::visible::VISUALS == 0
        && !matches!(id, "notifications" | "mod_overlay" | "gui" | "debug");
    let basico = crate::modules::extension(id) & crate::visible::VISUALS != 0
        && crate::modules::hud_basico();
    let detalle = if crate::modules::preferencias_anteriores(id) && m.disponible() {
        "Settings saved for next launch. Start Lunar from MooClient to apply them."
    } else if basico && m.disponible() {
        "Basic bridge v5. Start Lunar from MooClient for all settings."
    } else {
        m.detalle_estado()
    };
    escribir(
        hdc,
        if general {
            "Current setting"
        } else {
            "Preview"
        },
        Caja::nueva(c.l, c.t - 29, c.r, c.t - 4),
        f.mini,
        tema.texto_dim,
        DT_LEFT,
    );
    superficie(hdc, c, 12, rgb(35, 42, 61), rgb(20, 24, 36), tema.borde);
    if general {
        use crate::visuales::Control;
        let opciones = crate::visuales::opciones(id);
        if let Some(op) = opciones
            .iter()
            .find(|o| o.clave == key)
            .or_else(|| opciones.first())
        {
            let v = op.valor(id, cfg);
            let value = match op.tipo {
                Control::Barra(_, _, unidad) => valor_unidad(v, unidad),
                Control::Switch => if v == 0 { "Off" } else { "On" }.to_owned(),
                _ => v.to_string(),
            };
            let y = (c.t + c.b) / 2;
            escribir(
                hdc,
                &value,
                Caja::nueva(c.l + 5, y - 32, c.r - 5, y + 10),
                f.valor,
                tema.acento_claro,
                DT_CENTER | DT_END_ELLIPSIS,
            );
            escribir(
                hdc,
                op.nombre,
                Caja::nueva(c.l + 6, y + 13, c.r - 6, y + 36),
                f.tab,
                tema.texto,
                DT_CENTER | DT_END_ELLIPSIS,
            );
        }
    } else if matches!(id, "notifications" | "mod_overlay" | "gui" | "debug") {
        let saved = SaveDC(hdc);
        if saved != 0 {
            IntersectClipRect(hdc, c.l + 2, c.t + 2, c.r - 2, c.b - 2);
            crate::hud::vista_previa(hdc, c, cfg, id);
            RestoreDC(hdc, saved);
        }
    } else {
        let saved = SaveDC(hdc);
        if saved != 0 {
            SetGraphicsMode(hdc, GM_ADVANCED);
            IntersectClipRect(hdc, c.l + 2, c.t + 2, c.r - 2, c.b - 2);
            let xform = XFORM {
                eM11: 1.0,
                eM22: 1.0,
                eDx: c.l as f32,
                eDy: c.t as f32,
                ..Default::default()
            };
            if ModifyWorldTransform(hdc, &xform, MWT_LEFTMULTIPLY) != 0 {
                let (w, h) = (c.ancho(), c.alto());
                // Sparse guide marks keep the sample distinct from live game data.
                for y in (12..h).step_by(20) {
                    for x in (12..w).step_by(20) {
                        plano(hdc, Caja::nueva(x, y, x + 1, y + 1), 0, rgb(65, 62, 76));
                    }
                }
                crate::visible::Screen::preview_for(id, key).draw(hdc, w, h, &visual, cfg);
            }
            RestoreDC(hdc, saved);
        }
    }
    let mut rect = Caja::nueva(c.l, c.b + 10, c.r, r.b).rect();
    let old = SelectObject(hdc, f.sub);
    SetTextColor(hdc, tema.texto_dim);
    DrawTextW(
        hdc,
        crate::grafico::a_utf16(detalle).as_ptr(),
        -1,
        &mut rect,
        DT_LEFT | DT_WORDBREAK | DT_NOPREFIX,
    );
    SelectObject(hdc, old);
}

fn valor_unidad(valor: u32, unidad: &str) -> String {
    let unidad = if valor == 1 && matches!(unidad, " ticks" | " rows" | " uses") {
        unidad.trim_end_matches('s')
    } else {
        unidad
    };
    format!("{valor}{unidad}")
}

unsafe fn pintar_ajustes_visuales(
    hdc: HDC,
    mp: &ModulosPagina,
    id: &str,
    st: &Estado,
    tema: &Tema,
    f: &FuentesPanel,
) {
    use crate::visuales::{opciones, Control};
    let cfg = &st.config;
    for (i, (&op, &fila)) in opciones(id).iter().zip(&mp.visuales).enumerate() {
        if !fila.solapa(mp.area_lista) {
            continue;
        }
        let zona = op.zona(fila);
        let valor = op.valor(id, cfg);
        let encima = st.hover == Some(Hover::Visual(i));
        if i > 0 {
            plano(
                hdc,
                Caja::nueva(fila.l, fila.t, fila.r, fila.t + 1),
                0,
                tema.borde_suave,
            );
        }
        if let Control::Barra(min, max, unidad) = op.tipo {
            ajuste_numerico(
                hdc,
                zona,
                op.nombre,
                &valor_unidad(valor, unidad),
                fraccion(valor, (min, max)),
                encima,
                tema,
            );
            continue;
        }
        let edit = st.edicion.as_ref().filter(|e| e.fila == i);
        let alta = op.apilada(fila);
        let etiqueta = if alta {
            Caja::nueva(fila.l, fila.t, fila.r, zona.t)
        } else {
            Caja::nueva(fila.l, fila.t, zona.l - 4, fila.b)
        };
        escribir(
            hdc,
            op.nombre,
            etiqueta,
            if alta { f.tab } else { f.fila },
            tema.texto,
            DT_LEFT | DT_END_ELLIPSIS,
        );
        if let Some(e) = edit {
            let tip = if !e.completo() { "RRGGBB" } else { "Enter" };
            if alta {
                escribir(hdc, tip, etiqueta, f.mini, tema.acento_claro, DT_RIGHT);
            }
            let mut s = e.valor.clone();
            s.insert(e.cursor, '|');
            let antes = SelectObject(hdc, f.fila);
            let mut medida = windows_sys::Win32::Foundation::SIZE::default();
            // Align the start of long text so that the caret always stays inside
            // the clipped field, including multi-byte characters.
            let prefijo = crate::grafico::a_utf16(&s[..e.cursor]);
            if e.cursor > 0 {
                windows_sys::Win32::Graphics::Gdi::GetTextExtentPoint32W(
                    hdc,
                    prefijo.as_ptr(),
                    prefijo.len() as i32 - 1,
                    &mut medida,
                );
            }
            SelectObject(hdc, antes);
            let border = if e.completo() {
                tema.acento
            } else {
                rgb(247, 158, 106)
            };
            pintar_relleno(
                hdc,
                zona,
                7,
                if e.seleccionado {
                    rgb(85, 48, 66)
                } else {
                    tema.fondo
                },
                border,
                1,
            );
            let c = Caja::nueva(zona.l + 8, zona.t, zona.r - 8, zona.b);
            let offset = (medida.cx - c.ancho() + 8).max(0);
            let saved = SaveDC(hdc);
            if saved != 0 {
                IntersectClipRect(hdc, c.l, c.t, c.r, c.b);
                escribir(
                    hdc,
                    &s,
                    Caja::nueva(c.l - offset, c.t, c.r, c.b),
                    f.fila,
                    tema.texto,
                    DT_LEFT,
                );
                RestoreDC(hdc, saved);
            }
            if matches!(op.tipo, Control::Color) {
                escribir(hdc, "# RRGGBB", c, f.mini, tema.texto_dim, DT_RIGHT);
            }
            continue;
        }
        let hover = encima.then(|| op.valor_x(fila, st.cursor.0) as usize);
        match op.tipo {
            Control::Texto(_, pista) => {
                let valor = cfg.visuales.texto(id, op.clave);
                pintar_relleno(
                    hdc,
                    zona,
                    7,
                    rgb(37, 35, 43),
                    if encima {
                        tema.acento
                    } else {
                        tema.borde_suave
                    },
                    1,
                );
                let c = Caja::nueva(zona.l + 8, zona.t, zona.r - 8, zona.b);
                let (texto, color) = if valor.is_empty() {
                    (pista, tema.texto_dim)
                } else {
                    (valor, tema.texto)
                };
                escribir(hdc, texto, c, f.fila, color, DT_LEFT | DT_END_ELLIPSIS);
            }
            Control::Switch => switch_ajuste(hdc, zona, valor != 0, encima, tema),
            Control::Opciones(nombres) => {
                let cajas = |i: usize| op.segmento(fila, i as u32);
                match nombres {
                    [a, b] => selector(
                        hdc,
                        std::array::from_fn(cajas),
                        [*a, *b],
                        valor as usize,
                        hover,
                        true,
                        tema,
                    ),
                    [a, b, c] => selector(
                        hdc,
                        std::array::from_fn(cajas),
                        [*a, *b, *c],
                        valor as usize,
                        hover,
                        true,
                        tema,
                    ),
                    [a, b, c, d, e] => selector(
                        hdc,
                        std::array::from_fn(cajas),
                        [*a, *b, *c, *d, *e],
                        valor as usize,
                        hover,
                        true,
                        tema,
                    ),
                    _ => debug_assert!(false, "visual selector length"),
                }
            }
            Control::Color => {
                let extra = op.segmento(fila, PALETA.len() as u32);
                let custom = valor >= crate::visuales::RGB_EXACTO;
                let tono = if custom {
                    cfg.visuales.color_for(id, op.clave, tema.acento)
                } else {
                    rgb(42, 40, 51)
                };
                let borde = if hover == Some(PALETA.len()) || custom {
                    tema.texto
                } else {
                    tema.borde_suave
                };
                let y = (extra.t + extra.b) / 2;
                pintar_relleno(
                    hdc,
                    Caja::nueva(extra.l + 2, y - 10, extra.r - 1, y + 10),
                    6,
                    tono,
                    borde,
                    1,
                );
                let claro = (tono & 255) * 3 + ((tono >> 8) & 255) * 6 + (tono >> 16) > 1400;
                escribir(
                    hdc,
                    "#",
                    extra,
                    f.tab,
                    if claro { tema.fondo } else { tema.texto },
                    DT_CENTER,
                );
                for (j, (color, _)) in PALETA.iter().enumerate() {
                    let c = op.segmento(fila, j as u32);
                    let (x, y) = ((c.l + c.r) / 2, (c.t + c.b) / 2);
                    let radio = (c.ancho() / 2 - 4).clamp(4, 8);
                    let tono = if j == 0 {
                        cfg.acento.colorref()
                    } else {
                        color.colorref()
                    };
                    if valor == j as u32 || hover == Some(j) {
                        pintar_circulo(
                            hdc,
                            x,
                            y,
                            radio + 3,
                            tema.fondo,
                            if valor == j as u32 {
                                tema.texto
                            } else {
                                tema.texto_dim
                            },
                        );
                    }
                    pintar_circulo(hdc, x, y, radio, tono, tono);
                    if j == 0 {
                        pintar_circulo(hdc, x, y, 2, tema.fondo, tema.fondo);
                    }
                }
            }
            Control::Barra(..) => unreachable!(),
        }
    }
}

unsafe fn ajuste_numerico(
    hdc: HDC,
    pista: Caja,
    etiqueta: &str,
    valor: &str,
    proporcion: f32,
    hover: bool,
    tema: &Tema,
) {
    let f = fuentes_panel();
    let y = (pista.t + pista.b) / 2;
    let linea = Caja::nueva(pista.l - 6, y - 33, pista.r + 6, y - 11);
    unsafe {
        escribir(hdc, etiqueta, linea, f.fila, tema.texto, DT_LEFT);
        escribir(hdc, valor, linea, f.tab, tema.acento, DT_RIGHT);
        pista_slider(hdc, pista, proporcion, hover, tema);
    }
}

unsafe fn pintar_ajustes_clic(
    hdc: HDC,
    mp: &ModulosPagina,
    st: &Estado,
    tema: &Tema,
    f: &FuentesPanel,
) {
    let cfg = &st.config;
    let hover = st.hover;
    let a = mp.area_lista;
    let etiqueta = |control: Caja, nombre: &str| unsafe {
        escribir(
            hdc,
            nombre,
            Caja::nueva(a.l + 2, control.t, control.l - 8, control.b),
            f.fila,
            tema.texto,
            DT_LEFT | DT_END_ELLIPSIS,
        );
    };
    let seccion = |c: [Caja; 2], nombres: [&str; 2], elegido: bool, acciones: [Hover; 2]| unsafe {
        selector(
            hdc,
            c,
            nombres,
            elegido as usize,
            acciones.iter().position(|&h| Some(h) == hover),
            false,
            tema,
        );
    };
    let corto = a.ancho() < 340;
    unsafe {
        if st.ritmo {
            etiqueta(mp.patron_regular, "pattern");
            seccion(
                [mp.patron_regular, mp.patron_jitter],
                ["regular", "jitter"],
                cfg.auto_clicker_patron == PatronClic::Jitter,
                [Hover::AutoClickerRegular, Hover::AutoClickerJitter],
            );
            etiqueta(mp.randomize, "randomize");
            switch_ajuste(
                hdc,
                mp.randomize,
                cfg.auto_clicker_randomize,
                hover == Some(Hover::AutoClickerRandomize),
                tema,
            );
            etiqueta(mp.simular_agotamiento, "simulate fatigue");
            switch_ajuste(
                hdc,
                mp.simular_agotamiento,
                cfg.auto_clicker_simular_agotamiento,
                hover == Some(Hover::AutoClickerAgotamiento),
                tema,
            );
            return;
        }
        let rango = cfg.auto_clicker_cps_modo == CpsAutoClicker::Range;
        etiqueta(mp.activacion_hold, "activation");
        seccion(
            [mp.activacion_hold, mp.activacion_toggle],
            ["hold", "toggle"],
            cfg.auto_clicker_activacion == ActivacionAutoClicker::Toggle,
            [Hover::AutoClickerHold, Hover::AutoClickerToggle],
        );
        etiqueta(mp.tecla, "toggle key");
        let tecla = if st.capturando_tecla_auto_clicker {
            "press key".into()
        } else {
            nombre_tecla_auto_clicker(cfg.auto_clicker_key)
        };
        boton(
            hdc,
            mp.tecla,
            &tecla,
            st.capturando_tecla_auto_clicker,
            hover == Some(Hover::AutoClickerKey),
            true,
            tema,
        );
        etiqueta(mp.cps_fixed, if corto { "speed" } else { "click speed" });
        seccion(
            [mp.cps_fixed, mp.cps_range],
            ["fixed", "range"],
            rango,
            [Hover::AutoClickerFixed, Hover::AutoClickerRange],
        );
        let valor = if rango {
            cfg.auto_clicker_min_cps
        } else {
            cfg.auto_clicker_cps
        };
        ajuste_numerico(
            hdc,
            mp.cps,
            if rango { "minimum" } else { "target rate" },
            &format!("{valor} cps"),
            fraccion_cps(valor),
            hover == Some(Hover::Cps),
            tema,
        );
        if rango {
            let max = cfg.auto_clicker_max_cps;
            ajuste_numerico(
                hdc,
                mp.cps_max,
                "maximum",
                &format!("{max} cps"),
                fraccion_cps(max),
                hover == Some(Hover::AutoClickerMaxCps),
                tema,
            );
        }
    }
}
