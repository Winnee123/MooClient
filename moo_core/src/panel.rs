//! Layout e interacción del ClickGui de MooClient.

use crate::{
    config::{
        Config, ModoAim, AIM_ALCANCE_MAX, AIM_ALCANCE_MIN, AIM_FOV_MAX, AIM_FOV_MIN,
        AIM_REACCION_MAX, AIM_VARIACION_MAX, AIM_VELOCIDAD_MAX, AIM_VELOCIDAD_MIN,
        JUMP_RESET_ESPERA_MAX,
    },
    grafico::{caja_interruptor, Caja},
    modules::{indices_de, Categoria, MODULOS},
};

/// Límites visibles de FOV, alcance, yaw/tick, pitch/tick, reacción y variación.
pub const RANGOS_AIM: [(u32, u32); 6] = [
    (AIM_FOV_MIN, AIM_FOV_MAX),
    (AIM_ALCANCE_MIN, AIM_ALCANCE_MAX),
    (AIM_VELOCIDAD_MIN, AIM_VELOCIDAD_MAX),
    (AIM_VELOCIDAD_MIN, AIM_VELOCIDAD_MAX),
    (0, AIM_REACCION_MAX),
    (0, AIM_VARIACION_MAX),
];

/// Probabilidad, precisión mínima y máxima, retraso y espera límite.
pub const RANGOS_JUMP_RESET: [(u32, u32); 5] = [
    (0, 100),
    (0, 100),
    (0, 100),
    (0, JUMP_RESET_ESPERA_MAX),
    (0, JUMP_RESET_ESPERA_MAX),
];

pub fn ajuste_aim_visible(modo: ModoAim, indice: usize) -> bool {
    match modo {
        ModoAim::Silent => indice < 2,
        ModoAim::Normal => indice < 4,
        ModoAim::Human => indice < 6,
    }
}

pub const NOMBRES_HUD: [&str; 3] = ["watermark", "arraylist", "keystrokes"];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hover {
    Preferencia(usize),
    Pestana(usize),
    Volver,
    Cerrar,
    Ritmo(bool),
    FilaHud(usize),
    Muestra(usize),
    Slider(u8),
    Modulo(usize),
    InterruptorModulo(usize),
    EditarHud,
    RestablecerHud,
    Cps,
    AutoClickerMaxCps,
    AutoClickerHold,
    AutoClickerToggle,
    AutoClickerFixed,
    AutoClickerRange,
    AutoClickerKey,
    AutoClickerRegular,
    AutoClickerJitter,
    AutoClickerRandomize,
    AutoClickerAgotamiento,
    AimModo(usize),
    AimSlider(usize),
    JumpResetSlider(usize),
    Visual(usize),
    Perfil,
    Importar,
}

#[derive(Clone, Copy, Debug)]
pub struct PanelLayout {
    pub panel: Caja,
    pub logo: Caja,
    pub titulo: Caja,
    pub cerrar: Caja,
    pub pestanas: [Caja; Categoria::TODAS.len()],
    pub contenido: Caja,
}

pub fn layout_panel(w: i32, h: i32) -> PanelLayout {
    let ancho = (w - 40).clamp(320, 804).min((w - 12).max(240));
    let alto = (h - 32).clamp(408, 522).min((h - 12).max(280));
    let l = ((w - ancho) / 2).max(0);
    let t = ((h - alto) / 2).max(0);
    let panel = Caja::nueva(l, t, l + ancho, t + alto);
    // En ventanas estrechas las categorías pasan a una segunda línea.
    let doble = ancho < 650;
    let margen = if doble { 14 } else { 22 };
    let cy = t + if doble { 23 } else { 32 };
    let logo = Caja::nueva(l + margen, cy - 15, l + margen + 30, cy + 15);
    let titulo = Caja::nueva(logo.r + 9, cy - 16, logo.r + 102, cy + 16);
    let cerrar = Caja::nueva(panel.r - margen - 28, cy - 14, panel.r - margen, cy + 14);
    let (inicio, fin, arriba, abajo) = if doble {
        (l + margen, panel.r - margen, t + 46, t + 77)
    } else {
        (titulo.r + 14, cerrar.l - 14, t + 11, t + 53)
    };
    let mut pestanas = [Caja::default(); Categoria::TODAS.len()];
    let n = pestanas.len() as i32;
    let x = |j| inicio + j * (fin - inicio + 2) / n;
    for (i, pestana) in pestanas.iter_mut().enumerate() {
        *pestana = Caja::nueva(x(i as i32), arriba, x(i as i32 + 1) - 2, abajo);
    }
    let contenido = Caja::nueva(
        l + margen,
        abajo + if doble { 10 } else { 24 },
        panel.r - margen,
        panel.b - 17,
    );
    PanelLayout {
        panel,
        logo,
        titulo,
        cerrar,
        pestanas,
        contenido,
    }
}

pub struct HudPagina {
    pub previa: Caja,
    /// Vista desplazable del HUD; la barra ocupa su canaleta derecha.
    pub area_lista: Caja,
    pub max_scroll: usize,
    pub filas: [Caja; 3],
    pub editar: Caja,
    pub restablecer: Caja,
    pub etiqueta: Caja,
    pub muestras: [Caja; 8],
    /// (fila completa, pista del slider)
    pub sliders: [(Caja, Caja); 3],
}

pub fn layout_hud_pagina(lp: &PanelLayout, scroll: usize) -> HudPagina {
    const ALTO_HUD: i32 = 410;
    let area_lista = lp.contenido;
    let mut c = area_lista;
    // Deja una canaleta fija para el indicador de desplazamiento.
    c.r -= 10;
    let max_scroll = (ALTO_HUD - c.alto()).max(0) as usize;
    let desplazamiento = scroll.min(max_scroll) as i32;
    let y = |n: i32| c.t + n - desplazamiento;
    let derecha = if c.ancho() >= 660 {
        c.l + c.ancho() * 41 / 100
    } else {
        c.r
    };
    let previa = if derecha < c.r {
        Caja::nueva(derecha + 14, y(0), c.r, y(208))
    } else {
        Caja::default()
    };
    let mut filas = [Caja::nueva(0, 0, 0, 0); 3];
    for (i, fila) in filas.iter_mut().enumerate() {
        let inicio = i as i32 * 54;
        *fila = Caja::nueva(c.l, y(inicio), derecha, y(inicio + 48));
    }
    let medio = (c.l + derecha) / 2;
    let editar = Caja::nueva(c.l, y(166), medio - 6, y(208));
    let restablecer = Caja::nueva(medio + 6, y(166), derecha, y(208));
    let etiqueta = Caja::nueva(c.l, y(222), c.r, y(244));
    let mut muestras = [Caja::nueva(0, 0, 0, 0); 8];
    for (i, muestra) in muestras.iter_mut().enumerate() {
        let x = |j| c.l + (c.ancho() + 6) * j / 8;
        *muestra = Caja::nueva(x(i as i32), y(250), x(i as i32 + 1) - 6, y(286));
    }
    let mut sliders = [(Caja::nueva(0, 0, 0, 0), Caja::nueva(0, 0, 0, 0)); 3];
    for (i, (fila, pista)) in sliders.iter_mut().enumerate() {
        let inicio = 300 + i as i32 * 36;
        *fila = Caja::nueva(c.l, y(inicio), c.r, y(inicio + 32));
        let cy = (fila.t + fila.b) / 2;
        *pista = Caja::nueva(c.l + 24, cy - 6, c.r - 44, cy + 6);
    }
    HudPagina {
        previa,
        area_lista,
        max_scroll,
        filas,
        editar,
        restablecer,
        etiqueta,
        muestras,
        sliders,
    }
}

#[derive(Clone, Copy, Debug)]
pub struct FilaModulo {
    pub caja: Caja,
    pub indice: usize,
}

/// La lista y el editor son vistas excluyentes. Las cajas que no se
/// muestran quedan vacías y, por tanto, tampoco reciben eventos.
#[derive(Default)]
pub struct ModulosPagina {
    pub preferencias: [Caja; 4],
    pub filas: Vec<FilaModulo>,
    pub area_lista: Caja,
    pub max_scroll: usize,
    pub perfil: Caja,
    pub importar: Caja,
    pub detalles: Caja,
    pub resumen: Caja,
    pub medallon: Caja,
    pub volver: Caja,
    pub interruptor: Caja,
    pub ritmo: [Caja; 2],
    pub aim_modos: [Caja; 3],
    /// Solo la pista es interactiva, igual que en los ajustes de CPS.
    pub aim_sliders: [Caja; 6],
    pub jump_reset_sliders: [Caja; RANGOS_JUMP_RESET.len()],
    pub jump_reset_accuracy: Caja,
    pub visuales: Vec<Caja>,
    pub cps: Caja,
    pub cps_max: Caja,
    pub activacion_hold: Caja,
    pub activacion_toggle: Caja,
    pub cps_fixed: Caja,
    pub cps_range: Caja,
    pub tecla: Caja,
    pub patron_regular: Caja,
    pub patron_jitter: Caja,
    pub randomize: Caja,
    pub simular_agotamiento: Caja,
}

pub(crate) const PASO_MODULO: i32 = 48;
const ALTO_FILA_MODULO: i32 = 40;

pub fn layout_modulos_pagina(
    lp: &PanelLayout,
    categoria: Categoria,
    scroll: usize,
    seleccion: Option<usize>,
    cfg: &Config,
    ritmo: bool,
) -> ModulosPagina {
    if let Some(m) = seleccion
        .and_then(|i| MODULOS.get(i))
        .filter(|m| m.categoria == categoria)
    {
        return layout_detalle(lp.contenido, m.id, cfg, ritmo, scroll);
    }
    let mut c = lp.contenido;
    let mut mp = ModulosPagina::default();
    if categoria == Categoria::Utility {
        let derecha = c.r - 110;
        c.b -= 56;
        mp.perfil = Caja::nueva(c.l, c.b + 12, derecha - 8, c.b + 55);
        mp.importar = Caja::nueva(derecha, c.b + 12, c.r, c.b + 55);
    }
    mp.area_lista = c;
    c.r -= 10;
    let mut indices = indices_de(categoria);
    if !cfg.visuales.fijados.is_empty() {
        indices.sort_by_key(|&i| !cfg.visuales.fijados.contains(MODULOS[i].id));
    }
    let columnas = if c.ancho() >= 440 { 2 } else { 1 };
    let alto =
        indices.len().div_ceil(columnas) as i32 * PASO_MODULO - (PASO_MODULO - ALTO_FILA_MODULO);
    mp.max_scroll = (alto - c.alto()).max(0) as usize;
    let ancho_col = (c.ancho() - 12 * (columnas as i32 - 1)) / columnas as i32;
    for (pos, &indice) in indices.iter().enumerate() {
        let y = c.t - scroll.min(mp.max_scroll) as i32 + (pos / columnas) as i32 * PASO_MODULO;
        if y + ALTO_FILA_MODULO > c.t && y < c.b {
            let x = c.l + (pos % columnas) as i32 * (ancho_col + 12);
            mp.filas.push(FilaModulo {
                caja: Caja::nueva(x, y, x + ancho_col, y + ALTO_FILA_MODULO),
                indice,
            });
        }
    }
    mp
}

fn segmentos<const N: usize>(zona: Caja) -> [Caja; N] {
    let x = |i: usize| zona.l + i as i32 * zona.ancho() / N as i32;
    std::array::from_fn(|i| Caja::nueva(x(i), zona.t, x(i + 1), zona.b))
}

/// La portada y las pestañas quedan fijas mientras se desplazan los ajustes.
/// En una sola columna la portada se reduce a la cabecera del módulo.
fn layout_detalle(c: Caja, id: &str, cfg: &Config, ritmo: bool, scroll: usize) -> ModulosPagina {
    let mut mp = ModulosPagina::default();
    let dos = c.ancho() >= 564 && c.alto() >= 250;
    let izq = (c.ancho() * 36 / 100).clamp(211, 274);
    mp.resumen = if dos {
        Caja::nueva(c.l, c.t, c.l + izq, c.b)
    } else {
        Caja::nueva(c.l, c.t, c.r, c.t + 34)
    };
    let r = mp.resumen;
    mp.volver = Caja::nueva(r.l, r.t, r.l + 34, r.t + 34);
    mp.interruptor = Caja::nueva(r.r - 40, r.t + 1, r.r, r.t + 33);
    if dos {
        let lado = (r.alto() - 108).min(236).min(r.ancho() - 10);
        let x = (r.l + r.r - lado) / 2;
        let reserva = if matches!(id, "auto_clicker" | "aim_assist") {
            108
        } else {
            38
        };
        let y = r.t + 38 + (r.alto() - reserva - lado) / 2;
        mp.medallon = Caja::nueva(x, y, x + lado, y + lado);
    }
    let d = if dos {
        Caja::nueva(r.r + 40, c.t, c.r, c.b)
    } else {
        Caja::nueva(c.l, r.b + 7, c.r, c.b)
    };
    let opciones = crate::visuales::opciones(id);
    let mut d = d;
    if (!opciones.is_empty() || matches!(id, "auto_clicker" | "aim_assist" | "jump_reset"))
        && d.alto() > 90
    {
        let acciones: &[usize] = match id {
            "gui" => &[0, 3],
            "mod_overlay" => &[0, 2, 3],
            _ => &[0, 1, 2, 3],
        };
        let x = |i| d.l + i * (d.ancho() + 4) / acciones.len() as i32;
        for (n, &accion) in acciones.iter().enumerate() {
            mp.preferencias[accion] = Caja::nueva(x(n as i32), d.b - 32, x(n as i32 + 1) - 4, d.b);
        }
        d.b -= 41;
    }
    mp.detalles = d;
    if !opciones.is_empty() {
        let area = Caja::nueva(d.l, d.t + if dos { 0 } else { 2 }, d.r, d.b);
        let paso = (area.alto() / opciones.len() as i32).clamp(52, 64);
        mp.area_lista = area;
        mp.max_scroll = (paso * opciones.len() as i32 - area.alto()).max(0) as usize;
        let top = area.t - scroll.min(mp.max_scroll) as i32;
        let right = area.r - if mp.max_scroll > 0 { 14 } else { 2 };
        mp.visuales = (0..opciones.len())
            .map(|n| {
                let y = top + n as i32 * paso;
                Caja::nueva(area.l + 2, y, right, y + paso)
            })
            .collect();
        return mp;
    }
    let tabs = Caja::nueva(
        d.l,
        d.t,
        d.r,
        d.t + if id == "jump_reset" {
            0
        } else if dos {
            36
        } else {
            30
        },
    );
    let rango = cfg.auto_clicker_cps_modo == crate::config::CpsAutoClicker::Range;
    let cantidad = match id {
        "auto_clicker" => {
            mp.ritmo = segmentos(tabs);
            if ritmo {
                3
            } else if rango {
                5
            } else {
                4
            }
        }
        "aim_assist" => {
            mp.aim_modos = segmentos(tabs);
            RANGOS_AIM
                .iter()
                .enumerate()
                .filter(|(i, _)| ajuste_aim_visible(cfg.aim_modo, *i))
                .count() as i32
        }
        "jump_reset" => RANGOS_JUMP_RESET.len() as i32,
        _ => {
            mp.area_lista = d;
            return mp;
        }
    };
    let area = Caja::nueva(d.l, tabs.b + if dos { 11 } else { 4 }, d.r, d.b);
    mp.area_lista = area;
    let paso = (area.alto() / cantidad).clamp(48, if dos { 70 } else { 56 });
    mp.max_scroll = (paso * cantidad - area.alto()).max(0) as usize;
    let top = area.t - scroll.min(mp.max_scroll) as i32;
    let right = area.r - if mp.max_scroll > 0 { 13 } else { 2 };
    let izq = area.l + 2;
    let ancho = right - izq;
    let fila = |n| top + n * paso;
    let opcion = |n, ancho| {
        let y = fila(n) + paso / 2;
        Caja::nueva(right - ancho, y - 15, right, y + 15)
    };
    let dos_opciones = |n| {
        segmentos(opcion(
            n,
            (ancho * 55 / 100).clamp(128, 226).min(ancho - 72),
        ))
    };
    let pista = |n| {
        let y = fila(n) + paso / 2 + 11;
        Caja::nueva(izq + 6, y - 11, right - 6, y + 11)
    };
    if id == "aim_assist" {
        for i in 0..cantidad {
            mp.aim_sliders[i as usize] = pista(i);
        }
    } else if id == "jump_reset" {
        mp.jump_reset_accuracy = Caja::nueva(izq, fila(1), right, fila(3));
        mp.jump_reset_sliders = std::array::from_fn(|i| {
            let mut p = pista(i as i32);
            p.l += 8;
            p.r -= 8;
            p
        });
    } else if ritmo {
        [mp.patron_regular, mp.patron_jitter] = dos_opciones(0);
        mp.randomize = opcion(1, 42);
        mp.simular_agotamiento = opcion(2, 42);
    } else {
        [mp.activacion_hold, mp.activacion_toggle] = dos_opciones(0);
        mp.tecla = opcion(1, 96.min(ancho - 80));
        [mp.cps_fixed, mp.cps_range] = dos_opciones(2);
        mp.cps = pista(3);
        if rango {
            mp.cps_max = pista(4);
        }
    }
    mp
}

/// Valor 0..=255 que corresponde a una posición X dentro de la pista.
pub fn valor_slider_en(pista: Caja, x: i32) -> u8 {
    let ancho = (pista.r - pista.l).max(1);
    let relativo = (x - pista.l).clamp(0, ancho) as f32 / ancho as f32;
    (relativo * 255.0).round() as u8
}

pub fn aplicar_slider(color: &mut crate::config::Color, canal: u8, pista: Caja, x: i32) {
    let valor = valor_slider_en(pista, x);
    match canal {
        0 => color.r = valor,
        1 => color.g = valor,
        _ => color.b = valor,
    }
}

/// Devuelve el control del menú que está bajo el cursor.
pub fn hit_test_menu(
    w: i32,
    h: i32,
    pestana: Categoria,
    scroll: usize,
    seleccion: Option<usize>,
    cfg: &Config,
    ritmo: bool,
    x: i32,
    y: i32,
) -> Option<Hover> {
    let lp = layout_panel(w, h);
    if !lp.panel.contiene(x, y) {
        return None;
    }
    if lp.cerrar.contiene(x, y) {
        return Some(Hover::Cerrar);
    }
    for (i, caja) in lp.pestanas.iter().enumerate() {
        if caja.contiene(x, y) {
            return Some(Hover::Pestana(i));
        }
    }
    if !lp.contenido.contiene(x, y) {
        return None;
    }
    if pestana == Categoria::Hud {
        let hp = layout_hud_pagina(&lp, scroll);
        if hp.editar.contiene(x, y) {
            return Some(Hover::EditarHud);
        }
        if hp.restablecer.contiene(x, y) {
            return Some(Hover::RestablecerHud);
        }
        for (i, fila) in hp.filas.iter().enumerate() {
            if fila.contiene(x, y) {
                return Some(Hover::FilaHud(i));
            }
        }
        for (i, muestra) in hp.muestras.iter().enumerate() {
            if muestra.contiene(x, y) {
                return Some(Hover::Muestra(i));
            }
        }
        for (i, (fila, _)) in hp.sliders.iter().enumerate() {
            if fila.contiene(x, y) {
                return Some(Hover::Slider(i as u8));
            }
        }
        None
    } else {
        let mp = layout_modulos_pagina(&lp, pestana, scroll, seleccion, cfg, ritmo);
        if mp.volver.contiene(x, y) {
            return Some(Hover::Volver);
        }
        for (n, c) in mp.preferencias.iter().enumerate() {
            if c.contiene(x, y) {
                return Some(Hover::Preferencia(n));
            }
        }
        if let Some(i) = seleccion.filter(|&i| {
            mp.interruptor.contiene(x, y) && cfg.modulo_disponible(i) && MODULOS[i].id != "gui"
        }) {
            return Some(Hover::InterruptorModulo(i));
        }
        for (i, caja) in mp.ritmo.iter().enumerate() {
            if caja.contiene(x, y) {
                return Some(Hover::Ritmo(i == 1));
            }
        }
        for (i, caja) in mp.aim_modos.iter().enumerate() {
            if caja.contiene(x, y) {
                return Some(Hover::AimModo(i));
            }
        }
        if mp.perfil.contiene(x, y) {
            return Some(Hover::Perfil);
        }
        if mp.importar.contiene(x, y) {
            return Some(Hover::Importar);
        }
        // Los controles mantienen su geometría al desplazarse, pero solo la
        // porción dibujada dentro de la lista puede recibir clics.
        if !mp.area_lista.contiene(x, y) {
            return None;
        }
        if let Some(modulo) = seleccion.and_then(|i| MODULOS.get(i)) {
            for (i, (op, &fila)) in crate::visuales::opciones(modulo.id)
                .iter()
                .zip(&mp.visuales)
                .enumerate()
            {
                if op.zona(fila).contiene(x, y) {
                    return Some(Hover::Visual(i));
                }
            }
        }
        for (caja, hover) in [
            (mp.activacion_hold, Hover::AutoClickerHold),
            (mp.activacion_toggle, Hover::AutoClickerToggle),
            (mp.cps_fixed, Hover::AutoClickerFixed),
            (mp.cps_range, Hover::AutoClickerRange),
            (mp.tecla, Hover::AutoClickerKey),
            (mp.patron_regular, Hover::AutoClickerRegular),
            (mp.patron_jitter, Hover::AutoClickerJitter),
            (mp.randomize, Hover::AutoClickerRandomize),
            (mp.simular_agotamiento, Hover::AutoClickerAgotamiento),
        ] {
            if caja.contiene(x, y) {
                return Some(hover);
            }
        }
        if mp.cps.contiene(x, y) {
            return Some(Hover::Cps);
        }
        if cfg.auto_clicker_cps_modo == crate::config::CpsAutoClicker::Range
            && mp.cps_max.contiene(x, y)
        {
            return Some(Hover::AutoClickerMaxCps);
        }
        for (i, pista) in mp.aim_sliders.iter().enumerate() {
            if pista.contiene(x, y) {
                return Some(Hover::AimSlider(i));
            }
        }
        for (i, pista) in mp.jump_reset_sliders.iter().enumerate() {
            if pista.contiene(x, y) {
                return Some(Hover::JumpResetSlider(i));
            }
        }
        for fila in &mp.filas {
            if fila.caja.contiene(x, y) {
                let modulo = &MODULOS[fila.indice];
                if cfg.modulo_disponible(fila.indice) && modulo.id != "gui" {
                    let interruptor = caja_interruptor(fila.caja);
                    let zona = Caja::nueva(
                        interruptor.l - 6,
                        fila.caja.t + 3,
                        interruptor.r + 6,
                        fila.caja.b - 3,
                    );
                    if zona.contiene(x, y) {
                        return Some(Hover::InterruptorModulo(fila.indice));
                    }
                }
                return Some(Hover::Modulo(fila.indice));
            }
        }
        None
    }
}

/// Si el menú tapa una notificación, la mostramos en el borde de la
/// ventana, lejos del puntero. El panel no reserva una fila permanente.
pub fn aviso_temporal(w: i32, h: i32, cursor_y: i32) -> Caja {
    let ancho = (w - 16).clamp(0, 320);
    let x = (w - ancho) / 2;
    let y = if cursor_y >= h - 52 { 6 } else { h - 38 };
    Caja::nueva(x, y, x + ancho, y + 32)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Color;
    use crate::modules::{indice_por_id, MODULOS};

    fn punto_visible(caja: Caja, area: Caja) -> Option<(i32, i32)> {
        let l = caja.l.max(area.l);
        let t = caja.t.max(area.t);
        let r = caja.r.min(area.r);
        let b = caja.b.min(area.b);
        (r - l >= 4 && b - t >= 4).then_some((l + 2, t + 2))
    }

    #[test]
    fn el_panel_y_las_pestanas_quedan_dentro_de_la_pantalla() {
        for (w, h) in [(1280, 720), (854, 480), (420, 580), (320, 720), (320, 320)] {
            let lp = layout_panel(w, h);
            assert!(lp.panel.l >= 0 && lp.panel.t >= 0);
            assert!(lp.panel.r <= w && lp.panel.b <= h, "{w}x{h} {lp:?}");
            assert!(lp.logo.l > lp.panel.l && lp.logo.r < lp.panel.r);
            for par in lp.pestanas.windows(2) {
                assert!(par[0].r < par[1].l);
            }
            assert!(lp.pestanas[0].l >= lp.panel.l);
            assert!(lp.pestanas.last().unwrap().r <= lp.panel.r);
            assert!(lp.contenido.t > lp.pestanas[0].b);
            assert!(lp.contenido.b < lp.panel.b);
            let hp = layout_hud_pagina(&lp, 0);
            assert!(hp.filas[2].b < hp.etiqueta.t);
            assert!(hp.etiqueta.b < hp.muestras[0].t);
            assert!(hp.muestras[7].r <= lp.contenido.r || lp.contenido.ancho() < 280);
            let final_hud = layout_hud_pagina(&lp, hp.max_scroll);
            assert!(final_hud.sliders[2].0.b <= lp.contenido.b, "{w}x{h} {lp:?}");
        }
    }

    #[test]
    fn la_navegacion_no_se_superpone_al_titulo_ni_al_cierre() {
        for (w, h) in [(320, 320), (640, 430), (854, 480), (1280, 720)] {
            let lp = layout_panel(w, h);
            for (i, tab) in lp.pestanas.into_iter().enumerate() {
                assert!(!tab.solapa(lp.logo) && !tab.solapa(lp.titulo) && !tab.solapa(lp.cerrar));
                assert_eq!(
                    hit_test_menu(
                        w,
                        h,
                        Categoria::Combat,
                        0,
                        None,
                        &Config::default(),
                        false,
                        tab.l + 2,
                        tab.t + 2
                    ),
                    Some(Hover::Pestana(i))
                );
            }
        }
    }
    #[test]
    fn hud_pequeno_mantiene_controles_legibles_y_accesibles_con_scroll() {
        let (w, h) = (320, 320);
        let lp = layout_panel(w, h);
        let cfg = Config::default();
        let inicial = layout_hud_pagina(&lp, 0);
        assert!(inicial.max_scroll > 0);
        assert_eq!(inicial.filas[0].alto(), 48);
        assert_eq!(inicial.editar.alto(), 42);
        assert_eq!(inicial.muestras[0].alto(), 36);
        assert_eq!(inicial.sliders[0].0.alto(), 32);
        let mut filas = [false; 3];
        let mut muestras = [false; 8];
        let mut sliders = [false; 3];
        let mut editar = false;
        let mut restablecer = false;
        for scroll in (0..=inicial.max_scroll)
            .step_by(8)
            .chain(std::iter::once(inicial.max_scroll))
        {
            let hp = layout_hud_pagina(&lp, scroll);
            for (i, caja) in hp.filas.iter().enumerate() {
                if let Some((x, y)) = punto_visible(*caja, hp.area_lista) {
                    assert_eq!(
                        hit_test_menu(w, h, Categoria::Hud, scroll, None, &cfg, false, x, y),
                        Some(Hover::FilaHud(i))
                    );
                    filas[i] = true;
                }
            }
            for (caja, visto, esperado) in [
                (hp.editar, &mut editar, Hover::EditarHud),
                (hp.restablecer, &mut restablecer, Hover::RestablecerHud),
            ] {
                if let Some((x, y)) = punto_visible(caja, hp.area_lista) {
                    assert_eq!(
                        hit_test_menu(w, h, Categoria::Hud, scroll, None, &cfg, false, x, y),
                        Some(esperado)
                    );
                    *visto = true;
                }
            }
            for (i, caja) in hp.muestras.iter().enumerate() {
                if let Some((x, y)) = punto_visible(*caja, hp.area_lista) {
                    assert_eq!(
                        hit_test_menu(w, h, Categoria::Hud, scroll, None, &cfg, false, x, y),
                        Some(Hover::Muestra(i))
                    );
                    muestras[i] = true;
                }
            }
            for (i, (fila, _)) in hp.sliders.iter().enumerate() {
                if let Some((x, y)) = punto_visible(*fila, hp.area_lista) {
                    assert_eq!(
                        hit_test_menu(w, h, Categoria::Hud, scroll, None, &cfg, false, x, y),
                        Some(Hover::Slider(i as u8))
                    );
                    sliders[i] = true;
                }
            }
        }
        assert!(filas.into_iter().all(|v| v));
        assert!(muestras.into_iter().all(|v| v));
        assert!(sliders.into_iter().all(|v| v));
        assert!(editar && restablecer);
    }

    #[test]
    fn canaleta_de_scroll_no_activa_modulos() {
        let (w, h) = (1280, 720);
        let lp = layout_panel(w, h);
        let cfg = Config::default();
        let mp = layout_modulos_pagina(&lp, Categoria::Combat, 0, None, &Config::default(), false);
        let fila = mp.filas[1].caja;
        assert!(fila.r <= mp.area_lista.r - 10);
        assert_eq!(
            hit_test_menu(
                w,
                h,
                Categoria::Combat,
                0,
                None,
                &cfg,
                false,
                mp.area_lista.r - 5,
                fila.t + 5,
            ),
            None
        );
    }

    #[test]
    fn los_modulos_se_reparten_en_columnas_sin_solaparse() {
        let lp = layout_panel(1280, 720);
        let mp = layout_modulos_pagina(&lp, Categoria::Combat, 0, None, &Config::default(), false);
        let mut vistos = Vec::new();
        for scroll in 0..=mp.max_scroll {
            let pagina = layout_modulos_pagina(
                &lp,
                Categoria::Combat,
                scroll,
                None,
                &Config::default(),
                false,
            );
            for par in pagina.filas.windows(2) {
                assert!(!par[0].caja.contiene(par[1].caja.l, par[1].caja.t));
            }
            for fila in &pagina.filas {
                assert!(fila.caja.b > pagina.area_lista.t && fila.caja.t < pagina.area_lista.b);
                assert!(fila.caja.l >= pagina.area_lista.l && fila.caja.r <= pagina.area_lista.r);
                assert_eq!(MODULOS[fila.indice].categoria, Categoria::Combat);
                if !vistos.contains(&fila.indice) {
                    vistos.push(fila.indice);
                }
            }
        }
        assert_eq!(vistos.len(), 17);
        // Una sola columna en una ventana pequeña necesita desplazamiento.
        let pequeno = layout_panel(400, 385);
        let mp = layout_modulos_pagina(
            &pequeno,
            Categoria::Utility,
            0,
            None,
            &Config::default(),
            false,
        );
        assert!(mp.max_scroll > 0);
        let ultimo = layout_modulos_pagina(
            &pequeno,
            Categoria::Utility,
            mp.max_scroll,
            None,
            &Config::default(),
            false,
        );
        assert_eq!(
            ultimo.filas.last().map(|f| f.indice),
            indices_de(Categoria::Utility).last().copied()
        );
    }

    #[test]
    fn detalle_sustituye_la_lista_y_conserva_navegacion() {
        for (w, h) in [(320, 320), (410, 390), (640, 430), (854, 480), (1280, 720)] {
            let lp = layout_panel(w, h);
            let cfg = Config::default();
            for id in ["auto_clicker", "aim_assist", "auto_weapon", "friends"] {
                let i = indice_por_id(id).unwrap();
                let m = &MODULOS[i];
                let pagina = layout_modulos_pagina(&lp, m.categoria, 0, Some(i), &cfg, false);
                assert!(pagina.filas.is_empty() && pagina.perfil.ancho() == 0);
                assert!(!pagina.resumen.solapa(pagina.detalles));
                if w >= 640 {
                    assert!(pagina.medallon.ancho() > 0 && pagina.resumen.r < pagina.detalles.l);
                }
                let hit = |c: Caja| {
                    hit_test_menu(
                        w,
                        h,
                        m.categoria,
                        0,
                        Some(i),
                        &cfg,
                        false,
                        (c.l + c.r) / 2,
                        (c.t + c.b) / 2,
                    )
                };
                assert_eq!(hit(pagina.volver), Some(Hover::Volver));
                assert_eq!(
                    hit(pagina.interruptor),
                    m.disponible().then_some(Hover::InterruptorModulo(i))
                );
                assert_eq!(hit(lp.cerrar), Some(Hover::Cerrar));
            }
        }
    }

    #[test]
    fn ajustes_visibles_y_alcanzables_en_cada_seccion() {
        for (w, h) in [(320, 320), (400, 385), (640, 430), (854, 480), (1280, 720)] {
            let lp = layout_panel(w, h);
            let mut cfg = Config::default();
            cfg.auto_clicker_cps_modo = crate::config::CpsAutoClicker::Range;
            for (id, ritmo, modo) in [
                ("auto_clicker", false, ModoAim::Normal),
                ("auto_clicker", true, ModoAim::Normal),
                ("aim_assist", false, ModoAim::Normal),
                ("aim_assist", false, ModoAim::Silent),
                ("aim_assist", false, ModoAim::Human),
            ] {
                cfg.aim_modo = modo;
                let sel = indice_por_id(id);
                let pagina = |scroll| {
                    layout_modulos_pagina(&lp, Categoria::Combat, scroll, sel, &cfg, ritmo)
                };
                let max = pagina(0).max_scroll;
                let mut visibles = std::collections::HashSet::new();
                for scroll in (0..=max).step_by(48).chain(std::iter::once(max)) {
                    let mp = pagina(scroll);
                    let hit = |x, y| {
                        hit_test_menu(w, h, Categoria::Combat, scroll, sel, &cfg, ritmo, x, y)
                    };
                    for (i, caja) in mp.ritmo.iter().enumerate() {
                        if id == "auto_clicker" {
                            assert_eq!(hit(caja.l + 4, caja.t + 5), Some(Hover::Ritmo(i == 1)));
                        }
                    }
                    for (i, caja) in mp.aim_modos.iter().enumerate() {
                        if id == "aim_assist" {
                            assert_eq!(hit(caja.l + 4, caja.t + 5), Some(Hover::AimModo(i)));
                        }
                    }
                    let mut controles = vec![
                        (mp.activacion_hold, Hover::AutoClickerHold),
                        (mp.activacion_toggle, Hover::AutoClickerToggle),
                        (mp.tecla, Hover::AutoClickerKey),
                        (mp.cps_fixed, Hover::AutoClickerFixed),
                        (mp.cps_range, Hover::AutoClickerRange),
                        (mp.cps, Hover::Cps),
                        (mp.cps_max, Hover::AutoClickerMaxCps),
                        (mp.patron_regular, Hover::AutoClickerRegular),
                        (mp.patron_jitter, Hover::AutoClickerJitter),
                        (mp.randomize, Hover::AutoClickerRandomize),
                        (mp.simular_agotamiento, Hover::AutoClickerAgotamiento),
                    ];
                    for (i, pista) in mp.aim_sliders.iter().enumerate() {
                        controles.push((*pista, Hover::AimSlider(i)));
                    }
                    for (i, (caja, esperado)) in controles.into_iter().enumerate() {
                        if caja.ancho() == 0 {
                            continue;
                        }
                        assert!(
                            caja.alto() >= 22
                                && caja.l >= mp.area_lista.l
                                && caja.r <= mp.area_lista.r
                        );
                        let (x, y) = ((caja.l + caja.r) / 2, (caja.t + caja.b) / 2);
                        if mp.area_lista.contiene(x, y) {
                            assert_eq!(hit(x, y), Some(esperado));
                            visibles.insert(i);
                        }
                    }
                }
                let esperados = match (id, ritmo, modo) {
                    ("auto_clicker", false, _) => 0..7,
                    ("auto_clicker", true, _) => 7..11,
                    (_, _, ModoAim::Silent) => 11..13,
                    (_, _, ModoAim::Normal) => 11..15,
                    _ => 11..17,
                };
                assert_eq!(
                    visibles,
                    esperados.collect(),
                    "{w}×{h} {id} {modo:?} {ritmo}"
                );
            }
        }
    }

    #[test]
    fn jump_reset_pendiente_muestra_controles_sin_interruptor() {
        let indice = indice_por_id("jump_reset").unwrap();
        let cfg = Config::default();
        for (w, h) in [(320, 320), (640, 430), (1280, 720)] {
            let lp = layout_panel(w, h);
            let pagina = |scroll| {
                layout_modulos_pagina(&lp, Categoria::Move, scroll, Some(indice), &cfg, false)
            };
            let mp = pagina(0);
            let max = mp.max_scroll;
            assert_eq!(max > 0, w == 320);
            let mut visibles = [false; RANGOS_JUMP_RESET.len()];
            for scroll in (0..=max)
                .step_by(PASO_MODULO as usize)
                .chain(std::iter::once(max))
            {
                let pagina = pagina(scroll);
                for (i, pista) in pagina.jump_reset_sliders.iter().enumerate() {
                    assert!(pista.ancho() >= 100 && pista.alto() >= 22);
                    assert_eq!(pagina.jump_reset_accuracy.solapa(*pista), i == 1 || i == 2);
                    let (x, y) = ((pista.l + pista.r) / 2, (pista.t + pista.b) / 2);
                    let visible = pagina.area_lista.contiene(x, y);
                    let hit = hit_test_menu(
                        w,
                        h,
                        Categoria::Move,
                        scroll,
                        Some(indice),
                        &cfg,
                        false,
                        x,
                        y,
                    );
                    assert_eq!(hit == Some(Hover::JumpResetSlider(i)), visible);
                    visibles[i] |= visible;
                }
            }
            assert!(visibles.into_iter().all(|v| v));
            let x = (mp.interruptor.l + mp.interruptor.r) / 2;
            let y = (mp.interruptor.t + mp.interruptor.b) / 2;
            assert!(!matches!(
                hit_test_menu(w, h, Categoria::Move, 0, Some(indice), &cfg, false, x, y),
                Some(Hover::InterruptorModulo(_))
            ));
        }
    }

    #[test]
    fn hit_test_reconoce_pestanas_filas_muestras_y_sliders() {
        let (w, h) = (1280, 720);
        let lp = layout_panel(w, h);
        let cfg = Config::default();
        assert_eq!(
            hit_test_menu(
                w,
                h,
                Categoria::Hud,
                0,
                None,
                &cfg,
                false,
                lp.pestanas[2].l + 2,
                lp.pestanas[2].t + 2
            ),
            Some(Hover::Pestana(2))
        );
        let hp = layout_hud_pagina(&lp, 0);
        assert_eq!(
            hit_test_menu(
                w,
                h,
                Categoria::Hud,
                0,
                None,
                &cfg,
                false,
                hp.filas[1].l + 5,
                hp.filas[1].t + 5
            ),
            Some(Hover::FilaHud(1))
        );
        assert_eq!(
            hit_test_menu(
                w,
                h,
                Categoria::Hud,
                0,
                None,
                &cfg,
                false,
                hp.muestras[3].l + 2,
                hp.muestras[3].t + 2
            ),
            Some(Hover::Muestra(3))
        );
        assert_eq!(
            hit_test_menu(
                w,
                h,
                Categoria::Hud,
                0,
                None,
                &cfg,
                false,
                hp.sliders[1].1.l + 4,
                hp.sliders[1].1.t + 2
            ),
            Some(Hover::Slider(1))
        );
        assert_eq!(
            hit_test_menu(w, h, Categoria::Hud, 0, None, &cfg, false, 5, 5),
            None
        );
        let mp = layout_modulos_pagina(&lp, Categoria::Visual, 0, None, &Config::default(), false);
        let fila = mp.filas[0];
        assert_eq!(
            hit_test_menu(
                w,
                h,
                Categoria::Visual,
                0,
                None,
                &cfg,
                false,
                fila.caja.l + 4,
                fila.caja.t + 4,
            ),
            Some(Hover::Modulo(fila.indice))
        );
    }

    #[test]
    fn los_perfiles_ocupan_la_ultima_fila_sin_tapar_los_modulos() {
        for (w, h) in [(320, 320), (400, 385), (854, 480), (1280, 720)] {
            let lp = layout_panel(w, h);
            let mp = layout_modulos_pagina(
                &lp,
                Categoria::Utility,
                usize::MAX,
                None,
                &Config::default(),
                false,
            );
            let cfg = Config::default();
            assert!(mp.filas.iter().all(|f| f.caja.b <= mp.perfil.t));
            assert!(mp.perfil.r < mp.importar.l);
            assert_eq!(mp.importar.b, lp.contenido.b - 1);
            for (caja, boton) in [(mp.perfil, Hover::Perfil), (mp.importar, Hover::Importar)] {
                assert_eq!(
                    hit_test_menu(
                        w,
                        h,
                        Categoria::Utility,
                        mp.max_scroll,
                        None,
                        &cfg,
                        false,
                        caja.l + 3,
                        caja.t + 3
                    ),
                    Some(boton)
                );
            }
        }
    }

    #[test]
    fn los_avisos_se_apartan_del_puntero_y_caben_en_la_ventana() {
        for (w, h) in [(320, 320), (854, 480), (1280, 720)] {
            for y in [0, h / 2, h - 52, h - 1] {
                let aviso = aviso_temporal(w, h, y);
                assert!(aviso.l >= 0 && aviso.r <= w && aviso.t >= 0 && aviso.b <= h);
                assert!(!aviso.contiene(w / 2, y));
            }
        }
    }

    #[test]
    fn el_slider_convierte_posicion_en_canal_rgb() {
        let pista = Caja::nueva(100, 0, 355, 12);
        assert_eq!(valor_slider_en(pista, 0), 0);
        assert_eq!(valor_slider_en(pista, 100), 0);
        assert_eq!(valor_slider_en(pista, 355), 255);
        assert_eq!(valor_slider_en(pista, 999), 255);
        let mut color = Color::new(10, 20, 30);
        aplicar_slider(&mut color, 0, pista, 355);
        assert_eq!(color, Color::new(255, 20, 30));
        aplicar_slider(&mut color, 1, pista, 100);
        assert_eq!(color.g, 0);
        aplicar_slider(&mut color, 2, pista, 228);
        assert!(color.b > 120 && color.b < 136);
    }
}
