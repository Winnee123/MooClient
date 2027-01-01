//! Estado compartido del overlay y transiciones puras de ratón/rueda.

use std::time::{Duration, Instant};

use crate::{
    config::{
        tecla_auto_clicker_valida, ActivacionAutoClicker, Config, CpsAutoClicker, ModoAim,
        PatronClic, Posicion, CPS_MAXIMO, CPS_MINIMO, PALETA,
    },
    hud::{caja_elemento_hud, hud_bajo_cursor, mover_hud, ElementoHud},
    modules::Categoria,
    panel::{
        ajuste_aim_visible, aplicar_slider, hit_test_menu, layout_hud_pagina,
        layout_modulos_pagina, layout_panel, Hover, PASO_MODULO, RANGOS_AIM, RANGOS_JUMP_RESET,
    },
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ArrastreHud {
    pub elemento: ElementoHud,
    dx: i32,
    dy: i32,
    origen: Posicion,
    guardada: Posicion,
}

const SLIDER_CPS: u8 = 3;
const SLIDER_CPS_MAX: u8 = 4;
const SLIDER_AIM_BASE: u8 = 5;
const SLIDER_JUMP_RESET_BASE: u8 = SLIDER_AIM_BASE + RANGOS_AIM.len() as u8;
const SLIDER_VISUAL_BASE: u8 = SLIDER_JUMP_RESET_BASE + RANGOS_JUMP_RESET.len() as u8;
const DURACION_ARO: Duration = Duration::from_millis(200);

pub struct Estado {
    pub config: Config,
    pub menu_abierto: bool,
    pub editando_hud: bool,
    pub pestana: Categoria,
    /// Módulo abierto en la vista de ajustes; no forma parte del perfil.
    pub modulo_seleccionado: Option<usize>,
    inicio_aro: Option<Instant>,
    /// Pestaña de opciones de Auto Clicker: false = clicking, true = rhythm.
    pub ritmo: bool,
    pub hover: Option<Hover>,
    pub hover_hud: Option<ElementoHud>,
    pub scroll: usize,
    /// Posición de la lista que se recupera al volver desde los ajustes.
    pub scroll_lista: usize,
    pub arrastre: Option<ArrastreHud>,
    pub slider: Option<u8>,
    pub edicion: Option<crate::visuales::Edicion>,
    pub capturando_tecla_auto_clicker: bool,
    pub visible: bool,
    pub geometria: (i32, i32, i32, i32),
    /// Última posición relativa del ratón dentro del panel.
    pub cursor: (i32, i32),
    /// Última máscara de teclas dibujada en Keystrokes (para repintar solo si cambia).
    pub teclas: u8,
}

impl Estado {
    pub fn nuevo() -> Self {
        Self {
            config: Config::default(),
            menu_abierto: false,
            editando_hud: false,
            pestana: Categoria::Hud,
            modulo_seleccionado: None,
            inicio_aro: None,
            ritmo: false,
            hover: None,
            hover_hud: None,
            scroll: 0,
            scroll_lista: 0,
            arrastre: None,
            slider: None,
            edicion: None,
            capturando_tecla_auto_clicker: false,
            visible: false,
            geometria: (0, 0, 0, 0),
            cursor: (0, 0),
            teclas: 0,
        }
    }

    pub fn progreso_aro(&self, ahora: Instant) -> f32 {
        let Some(inicio) = self.inicio_aro else {
            return 1.0;
        };
        let t = ahora.saturating_duration_since(inicio).as_secs_f32() / DURACION_ARO.as_secs_f32();
        1.0 - (1.0 - t.min(1.0)).powi(3)
    }

    /// Solicita el último fotograma completo antes de dejar de repintar.
    pub fn animar_aro(&mut self, ahora: Instant) -> bool {
        let Some(inicio) = self.inicio_aro else {
            return false;
        };
        if ahora.saturating_duration_since(inicio) >= DURACION_ARO {
            self.inicio_aro = None;
        }
        true
    }

    /// Confirma una tecla capturada por el procedimiento de ventana.
    /// Devuelve true si la preferencia cambió y debe guardarse.
    pub fn registrar_tecla_auto_clicker(&mut self, vk: u32) -> bool {
        if !self.capturando_tecla_auto_clicker || !tecla_auto_clicker_valida(vk) {
            return false;
        }
        self.capturando_tecla_auto_clicker = false;
        let cambio = self.config.auto_clicker_key != vk;
        self.config.auto_clicker_key = vk;
        cambio
    }

    pub fn cancelar_captura_auto_clicker(&mut self) -> bool {
        std::mem::take(&mut self.capturando_tecla_auto_clicker)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EfectoClic {
    pub guardar: bool,
    pub cerrar_menu: bool,
}

/// Deja el menú abierto y termina cualquier interacción pendiente.
/// Devuelve true si los cambios todavía necesitan guardarse.
pub fn volver_al_panel(st: &mut Estado) -> bool {
    st.edicion = None;
    st.editando_hud = false;
    st.cancelar_captura_auto_clicker();
    st.hover = None;
    st.hover_hud = None;
    soltar(st)
}

/// Regresa a la lista desde los ajustes y recupera su posición de desplazamiento.
/// Devuelve false si la lista ya estaba visible.
pub fn volver_a_lista(st: &mut Estado) -> bool {
    st.edicion = None;
    if st.modulo_seleccionado.take().is_none() {
        return false;
    }
    st.inicio_aro = None;
    st.scroll = st.scroll_lista;
    st.scroll_lista = 0;
    st.ritmo = false;
    st.cancelar_captura_auto_clicker();
    st.hover = None;
    st.hover_hud = None;
    soltar(st);
    true
}

/// Abre o cierra el ClickGui. Devuelve el nuevo estado si cambió.
pub fn cambiar_menu(st: &mut Estado, abrir: Option<bool>) -> Option<bool> {
    if !st.visible {
        return None;
    }
    let abrir = abrir.unwrap_or(!st.menu_abierto);
    if st.menu_abierto == abrir {
        return None;
    }
    st.menu_abierto = abrir;
    volver_al_panel(st);
    volver_a_lista(st);
    if abrir {
        st.scroll = 0;
        st.scroll_lista = 0;
        st.ritmo = false;
    }
    Some(abrir)
}

/// Clic izquierdo con el menú abierto: inicia arrastre de HUD, pulsa un
/// control del panel o cierra el menú si se hace clic fuera.
pub fn clic_abajo(st: &mut Estado, w: i32, h: i32, x: i32, y: i32) -> EfectoClic {
    let mut efecto = EfectoClic::default();
    if !st.menu_abierto {
        return efecto;
    }

    // Cualquier ajuste manual toma el control del aro inmediatamente.
    st.inicio_aro = None;
    let lp = layout_panel(w, h);
    // El panel tiene prioridad en su área. En el editor queda oculta
    // toda la interfaz salvo los elementos del HUD.
    if st.editando_hud || !lp.panel.contiene(x, y) {
        if st.editando_hud {
            if let Some(indice) = crate::hud::modulo_bajo_cursor(w, h, &st.config, x, y) {
                if st.config.modulo_activo(indice) {
                    st.config.alternar_modulo(indice);
                    st.hover = Some(Hover::InterruptorModulo(indice));
                    efecto.guardar = true;
                    return efecto;
                }
            }
        }
        if let Some(elemento) = hud_bajo_cursor(w, h, &st.config, x, y).filter(|&e| {
            st.editando_hud || !lp.panel.solapa(caja_elemento_hud(e, w, h, &st.config))
        }) {
            let caja = caja_elemento_hud(elemento, w, h, &st.config);
            st.arrastre = Some(ArrastreHud {
                elemento,
                dx: x - caja.l,
                dy: y - caja.t,
                origen: Posicion {
                    x: caja.l,
                    y: caja.t,
                },
                guardada: st.config.pos_hud(elemento.indice()),
            });
            st.slider = None;
            st.hover = None;
            st.hover_hud = Some(elemento);
        } else if st.editando_hud {
            efecto.guardar = volver_al_panel(st);
        } else {
            efecto.cerrar_menu = cambiar_menu(st, Some(false)).is_some();
        }
        return efecto;
    }

    let resultado = hit_test_menu(
        w,
        h,
        st.pestana,
        st.scroll,
        st.modulo_seleccionado,
        &st.config,
        st.ritmo,
        x,
        y,
    );
    if resultado != Some(Hover::AutoClickerKey) {
        st.cancelar_captura_auto_clicker();
    }
    st.hover = resultado;
    st.hover_hud = None;
    match resultado {
        Some(Hover::Preferencia(accion)) => {
            let Some(indice) = st.modulo_seleccionado else {
                return efecto;
            };
            let id = crate::modules::MODULOS[indice].id;
            let v = &mut st.config.visuales;
            let conjunto = match accion {
                0 => {
                    st.scroll_lista = 0;
                    &mut v.fijados
                }
                1 => &mut v.sin_lista,
                2 => &mut v.sin_aviso,
                3 => {
                    st.config.restablecer_modulo(id);
                    st.scroll = 0;
                    st.ritmo = false;
                    st.slider = None;
                    efecto.guardar = true;
                    return efecto;
                }
                _ => return efecto,
            };
            if !conjunto.remove(id) {
                conjunto.insert(id);
            }
            efecto.guardar = true;
        }
        Some(Hover::Cerrar) => {
            efecto.guardar = soltar(st);
            efecto.cerrar_menu = cambiar_menu(st, Some(false)).is_some();
        }
        Some(Hover::Volver) => {
            efecto.guardar = soltar(st);
            volver_a_lista(st);
        }
        Some(Hover::Ritmo(ritmo)) => {
            if st.ritmo != ritmo {
                st.ritmo = ritmo;
                st.scroll = 0;
                st.slider = None;
            }
        }
        Some(Hover::Pestana(i)) => {
            if let Some(categoria) = Categoria::TODAS.get(i) {
                st.pestana = *categoria;
                st.scroll = 0;
                st.scroll_lista = 0;
                st.modulo_seleccionado = None;
                st.ritmo = false;
            }
            st.slider = None;
        }
        Some(Hover::FilaHud(i)) => {
            st.config.alternar_hud(i);
            efecto.guardar = true;
        }
        Some(Hover::EditarHud) => {
            st.editando_hud = true;
            st.hover = None;
        }
        Some(Hover::RestablecerHud) => {
            for elemento in ElementoHud::TODOS {
                let i = elemento.indice();
                if st.config.pos_hud(i) != Posicion::AUTO {
                    st.config
                        .fijar_pos_hud(i, Posicion::AUTO.x, Posicion::AUTO.y);
                    efecto.guardar = true;
                }
            }
        }
        Some(Hover::Muestra(i)) => {
            if let Some((color, _)) = PALETA.get(i) {
                st.config.acento = *color;
                efecto.guardar = true;
            }
        }
        Some(Hover::Slider(canal)) => {
            st.slider = Some(canal);
            actualizar_slider(st, canal, &lp, x);
        }
        Some(Hover::Cps) => {
            st.slider = Some(SLIDER_CPS);
            actualizar_slider(st, SLIDER_CPS, &lp, x);
        }
        Some(Hover::AutoClickerMaxCps) => {
            if st.config.auto_clicker_cps_modo == CpsAutoClicker::Range {
                st.slider = Some(SLIDER_CPS_MAX);
                actualizar_slider(st, SLIDER_CPS_MAX, &lp, x);
            }
        }
        Some(Hover::AutoClickerHold) => {
            efecto.guardar = st.config.auto_clicker_activacion != ActivacionAutoClicker::Hold;
            st.config.auto_clicker_activacion = ActivacionAutoClicker::Hold;
        }
        Some(Hover::AutoClickerToggle) => {
            efecto.guardar = st.config.auto_clicker_activacion != ActivacionAutoClicker::Toggle;
            st.config.auto_clicker_activacion = ActivacionAutoClicker::Toggle;
        }
        Some(Hover::AutoClickerFixed) => {
            efecto.guardar = st.config.auto_clicker_cps_modo != CpsAutoClicker::Fixed;
            st.config.auto_clicker_cps_modo = CpsAutoClicker::Fixed;
            st.scroll = 0;
        }
        Some(Hover::AutoClickerRange) => {
            efecto.guardar = st.config.auto_clicker_cps_modo != CpsAutoClicker::Range;
            st.config.auto_clicker_cps_modo = CpsAutoClicker::Range;
            st.scroll = 0;
        }
        Some(Hover::AutoClickerKey) => {
            st.capturando_tecla_auto_clicker = true;
            st.slider = None;
        }
        Some(Hover::AutoClickerRegular) => {
            efecto.guardar = st.config.auto_clicker_patron != PatronClic::Regular;
            st.config.auto_clicker_patron = PatronClic::Regular;
        }
        Some(Hover::AutoClickerJitter) => {
            efecto.guardar = st.config.auto_clicker_patron != PatronClic::Jitter;
            st.config.auto_clicker_patron = PatronClic::Jitter;
        }
        Some(Hover::AutoClickerRandomize) => {
            st.config.auto_clicker_randomize = !st.config.auto_clicker_randomize;
            efecto.guardar = true;
        }
        Some(Hover::AutoClickerAgotamiento) => {
            st.config.auto_clicker_simular_agotamiento =
                !st.config.auto_clicker_simular_agotamiento;
            efecto.guardar = true;
        }
        Some(Hover::AimModo(i)) => {
            let modo = match i {
                0 => ModoAim::Normal,
                1 => ModoAim::Silent,
                2 => ModoAim::Human,
                _ => return efecto,
            };
            efecto.guardar = st.config.aim_modo != modo;
            st.config.aim_modo = modo;
            if modo == ModoAim::Silent && !crate::modules::silent_disponible() {
                if let Some(aim) = crate::modules::indice_por_id("aim_assist") {
                    if st.config.modulos[aim] {
                        st.config.modulos[aim] = false;
                        efecto.guardar = true;
                    }
                }
            }
            st.scroll = 0;
        }
        Some(Hover::AimSlider(i)) if ajuste_aim_visible(st.config.aim_modo, i) => {
            st.slider = Some(SLIDER_AIM_BASE + i as u8);
            actualizar_slider(st, SLIDER_AIM_BASE + i as u8, &lp, x);
        }
        Some(Hover::AimSlider(_)) => {}
        Some(Hover::JumpResetSlider(i)) if i < RANGOS_JUMP_RESET.len() => {
            st.slider = Some(SLIDER_JUMP_RESET_BASE + i as u8);
            actualizar_slider(st, SLIDER_JUMP_RESET_BASE + i as u8, &lp, x);
        }
        Some(Hover::JumpResetSlider(_)) => {}
        Some(Hover::Visual(i)) => {
            let Some(indice) = st.modulo_seleccionado else {
                return efecto;
            };
            let id = crate::modules::MODULOS[indice].id;
            let Some(&op) = crate::visuales::opciones(id).get(i) else {
                return efecto;
            };
            let canal = SLIDER_VISUAL_BASE + i as u8;
            use crate::visuales::{Control, Edicion};
            let custom = matches!(op.tipo, Control::Color) && {
                let pagina = layout_modulos_pagina(
                    &lp,
                    st.pestana,
                    st.scroll,
                    Some(indice),
                    &st.config,
                    false,
                );
                op.valor_x(pagina.visuales[i], x) == PALETA.len() as u32
            };
            if custom || matches!(op.tipo, Control::Texto(..)) {
                st.edicion = Some(Edicion::nueva(
                    id,
                    i,
                    op,
                    &st.config.visuales,
                    st.config.acento.colorref(),
                ));
            } else if matches!(op.tipo, Control::Barra(..)) {
                st.slider = Some(canal);
                actualizar_slider(st, canal, &lp, x);
            } else {
                efecto.guardar = actualizar_slider(st, canal, &lp, x);
            }
        }
        Some(Hover::Modulo(indice)) => {
            let modulo = &crate::modules::MODULOS[indice];
            if modulo.id == "gui" {
                st.pestana = Categoria::Hud;
                st.hover = None;
                st.scroll = 0;
                st.scroll_lista = 0;
                st.modulo_seleccionado = None;
                st.ritmo = false;
                return efecto;
            }
            if st.config.modulo_disponible(indice) {
                // La zona del interruptor ya se procesó por separado en el hit test.
                clic_derecho(st, w, h, x, y);
            }
        }
        Some(Hover::InterruptorModulo(indice)) => {
            if st.config.modulo_disponible(indice) {
                st.config.alternar_modulo(indice);
                efecto.guardar = true;
            }
        }
        Some(Hover::Perfil | Hover::Importar) | None => {}
    }
    efecto
}

/// El botón derecho abre la vista de ajustes de un módulo. Dentro de esa vista
/// vuelve a la lista sin modificar la configuración persistente.
pub fn clic_derecho(st: &mut Estado, w: i32, h: i32, x: i32, y: i32) -> bool {
    // El botón izquierdo debe completar su arrastre y guardar antes de navegar.
    if !st.menu_abierto || st.editando_hud || st.slider.is_some() || st.arrastre.is_some() {
        return false;
    }
    let lp = layout_panel(w, h);
    if !lp.contenido.contiene(x, y) {
        return false;
    }
    if st.modulo_seleccionado.is_some() {
        return volver_a_lista(st);
    }
    let indice = match hit_test_menu(
        w, h, st.pestana, st.scroll, None, &st.config, st.ritmo, x, y,
    ) {
        Some(Hover::Modulo(i) | Hover::InterruptorModulo(i)) => i,
        _ => return false,
    };
    let id = crate::modules::MODULOS[indice].id;
    st.cursor = (x, y);
    st.capturando_tecla_auto_clicker = false;
    st.slider = None;
    st.scroll_lista = st.scroll;
    st.scroll = 0;
    st.ritmo = false;
    st.modulo_seleccionado = Some(indice);
    let detalle = layout_modulos_pagina(&lp, st.pestana, 0, Some(indice), &st.config, false);
    st.inicio_aro = (detalle.medallon.ancho() > 0
        && (st.config.modulo_activo(indice) || matches!(id, "auto_clicker" | "aim_assist")))
    .then(Instant::now);
    st.hover = None;
    true
}

fn actualizar_slider(st: &mut Estado, canal: u8, lp: &crate::panel::PanelLayout, x: i32) -> bool {
    if canal >= SLIDER_VISUAL_BASE {
        let i = (canal - SLIDER_VISUAL_BASE) as usize;
        let Some(indice) = st.modulo_seleccionado else {
            return false;
        };
        let id = crate::modules::MODULOS[indice].id;
        let Some(&op) = crate::visuales::opciones(id).get(i) else {
            return false;
        };
        let mp = layout_modulos_pagina(lp, st.pestana, st.scroll, Some(indice), &st.config, false);
        let Some(&fila) = mp.visuales.get(i) else {
            return false;
        };
        if matches!(op.clave, "watermark" | "keystrokes") {
            st.config
                .alternar_hud(if op.clave == "watermark" { 0 } else { 2 });
            return true;
        }
        let valor = if matches!(op.tipo, crate::visuales::Control::Switch) {
            u32::from(!st.config.visuales.on(id, op.clave))
        } else {
            op.valor_x(fila, x)
        };
        return st.config.visuales.set(id, op, valor);
    }
    if canal >= SLIDER_JUMP_RESET_BASE {
        let indice = (canal - SLIDER_JUMP_RESET_BASE) as usize;
        let Some(&(minimo, maximo)) = RANGOS_JUMP_RESET.get(indice) else {
            return false;
        };
        let Some(seleccion) = st.modulo_seleccionado else {
            return false;
        };
        if crate::modules::MODULOS[seleccion].id != "jump_reset" {
            return false;
        }
        let mp = layout_modulos_pagina(
            lp,
            Categoria::Move,
            st.scroll,
            st.modulo_seleccionado,
            &st.config,
            st.ritmo,
        );
        let pista = mp.jump_reset_sliders[indice];
        if pista.ancho() <= 0 {
            return false;
        }
        let ancho = pista.ancho() as u32;
        let dx = (x - pista.l).clamp(0, pista.ancho()) as u32;
        let valor = minimo + (dx * (maximo - minimo) + ancho / 2) / ancho;
        let cfg = &mut st.config;
        let (campo, nuevo) = match indice {
            0 => (&mut cfg.jump_reset_chance_pct, valor),
            // Al cruzar los extremos de Accuracy, el otro sigue al que se arrastra.
            1 => {
                cfg.jump_reset_accuracy_max_pct = cfg.jump_reset_accuracy_max_pct.max(valor);
                (&mut cfg.jump_reset_accuracy_min_pct, valor)
            }
            2 => {
                cfg.jump_reset_accuracy_min_pct = cfg.jump_reset_accuracy_min_pct.min(valor);
                (&mut cfg.jump_reset_accuracy_max_pct, valor)
            }
            3 => (
                &mut cfg.jump_reset_delay_ms,
                valor.min(cfg.jump_reset_max_wait_ms),
            ),
            4 => {
                cfg.jump_reset_delay_ms = cfg.jump_reset_delay_ms.min(valor);
                (&mut cfg.jump_reset_max_wait_ms, valor)
            }
            _ => return false,
        };
        let antes = *campo;
        *campo = nuevo;
        return antes != nuevo;
    }
    if canal >= SLIDER_AIM_BASE {
        let indice = (canal - SLIDER_AIM_BASE) as usize;
        let Some(&(minimo, maximo)) = RANGOS_AIM.get(indice) else {
            return false;
        };
        if !ajuste_aim_visible(st.config.aim_modo, indice) {
            return false;
        }
        let mp = layout_modulos_pagina(
            lp,
            Categoria::Combat,
            st.scroll,
            st.modulo_seleccionado,
            &st.config,
            st.ritmo,
        );
        let pista = mp.aim_sliders[indice];
        let ancho = pista.ancho().max(1) as u32;
        let dx = (x - pista.l).clamp(0, pista.ancho().max(1)) as u32;
        let valor = minimo + (dx * (maximo - minimo) + ancho / 2) / ancho;
        let ajustes = match st.config.aim_modo {
            ModoAim::Normal => &mut st.config.aim_normal,
            ModoAim::Silent => &mut st.config.aim_silent,
            ModoAim::Human => &mut st.config.aim_human,
        };
        let campo = match indice {
            0 => &mut ajustes.fov_grados,
            1 => &mut ajustes.alcance_decimas,
            2 => &mut ajustes.yaw_decimas,
            3 => &mut ajustes.pitch_decimas,
            4 => &mut ajustes.reaccion_ms,
            5 => &mut ajustes.variacion_pct,
            _ => return false,
        };
        let antes = *campo;
        *campo = valor;
        return antes != valor;
    }
    if canal == SLIDER_CPS || canal == SLIDER_CPS_MAX {
        let mp = layout_modulos_pagina(
            lp,
            Categoria::Combat,
            st.scroll,
            st.modulo_seleccionado,
            &st.config,
            st.ritmo,
        );
        let pista = if canal == SLIDER_CPS_MAX {
            mp.cps_max
        } else {
            mp.cps
        };
        let ancho = pista.ancho().max(1);
        let dx = (x - pista.l).clamp(0, ancho) as u32;
        let ancho = ancho as u32;
        let valor = CPS_MINIMO + (dx * (CPS_MAXIMO - CPS_MINIMO) + ancho / 2) / ancho;
        if canal == SLIDER_CPS_MAX {
            let antes = st.config.auto_clicker_max_cps;
            st.config.auto_clicker_max_cps = valor.max(st.config.auto_clicker_min_cps);
            return antes != st.config.auto_clicker_max_cps;
        }
        if st.config.auto_clicker_cps_modo == CpsAutoClicker::Range {
            let antes = st.config.auto_clicker_min_cps;
            st.config.auto_clicker_min_cps = valor.min(st.config.auto_clicker_max_cps);
            return antes != st.config.auto_clicker_min_cps;
        }
        let antes = st.config.auto_clicker_cps;
        st.config.auto_clicker_cps = valor;
        return antes != valor;
    }
    let hp = layout_hud_pagina(lp, st.scroll);
    if let Some((_, pista)) = hp.sliders.get(canal as usize) {
        let antes = st.config.acento;
        aplicar_slider(&mut st.config.acento, canal, *pista, x);
        return antes != st.config.acento;
    }
    false
}

/// Movimiento del ratón: arrastre activo, slider activo o actualización de hover.
pub fn movimiento(st: &mut Estado, w: i32, h: i32, x: i32, y: i32) -> bool {
    if let Some(arrastre) = st.arrastre {
        let (x, y) = (x - arrastre.dx, y - arrastre.dy);
        // Un clic o un viaje de ida y vuelta conserva el anclaje automático.
        if (Posicion { x, y }) == arrastre.origen {
            let i = arrastre.elemento.indice();
            let antes = st.config.pos_hud(i);
            let pos = arrastre.guardada;
            st.config.fijar_pos_hud(i, pos.x, pos.y);
            return antes != pos;
        }
        return mover_hud(&mut st.config, arrastre.elemento, x, y, w, h);
    }
    if let Some(canal) = st.slider {
        return actualizar_slider(st, canal, &layout_panel(w, h), x);
    }

    let sobre_panel = !st.editando_hud && layout_panel(w, h).panel.contiene(x, y);
    let hover_hud = if st.menu_abierto && !sobre_panel {
        hud_bajo_cursor(w, h, &st.config, x, y)
    } else {
        None
    };
    let hover = if st.menu_abierto && sobre_panel {
        hit_test_menu(
            w,
            h,
            st.pestana,
            st.scroll,
            st.modulo_seleccionado,
            &st.config,
            st.ritmo,
            x,
            y,
        )
    } else {
        None
    };
    if hover_hud != st.hover_hud || hover != st.hover {
        st.hover_hud = hover_hud;
        st.hover = hover;
        true
    } else {
        false
    }
}

/// Suelta el botón izquierdo. Devuelve true si hay que guardar la configuración.
pub fn soltar(st: &mut Estado) -> bool {
    let movido = st
        .arrastre
        .take()
        .is_some_and(|a| a.guardada != st.config.pos_hud(a.elemento.indice()));
    st.slider.take().is_some() || movido
}

/// Rueda del ratón sobre la página actual del panel.
pub fn rueda(st: &mut Estado, delta: i32, w: i32, h: i32) -> bool {
    if !st.menu_abierto
        || st.editando_hud
        || delta == 0
        || st.arrastre.is_some()
        || st.slider.is_some()
    {
        return false;
    }
    let lp = layout_panel(w, h);
    let max = if st.pestana == Categoria::Hud {
        layout_hud_pagina(&lp, st.scroll).max_scroll
    } else {
        layout_modulos_pagina(
            &lp,
            st.pestana,
            st.scroll,
            st.modulo_seleccionado,
            &st.config,
            st.ritmo,
        )
        .max_scroll
    };
    if max == 0 {
        return false;
    }
    let pasos = (delta.unsigned_abs() as usize / 120).max(1);
    let paso = if st.modulo_seleccionado.is_some() {
        PASO_MODULO as usize
    } else {
        PASO_MODULO as usize * 2
    };
    let avance = paso.saturating_mul(pasos);
    let nuevo = if delta < 0 {
        st.scroll.saturating_add(avance).min(max)
    } else {
        st.scroll.saturating_sub(avance)
    };
    if nuevo != st.scroll {
        st.scroll = nuevo;
        true
    } else {
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{config::ACENTO_POR_DEFECTO, modules::indice_por_id};

    fn estado_con_menu(w: i32, h: i32) -> Estado {
        let mut st = Estado::nuevo();
        st.visible = true;
        st.config = Config::default();
        st.menu_abierto = true;
        st.pestana = Categoria::Hud;
        st.geometria = (0, 0, w, h);
        st
    }

    #[test]
    fn clic_derecho_cubre_los_40_modulos_y_no_ofrece_ajustes_ficticios() {
        use crate::{bridge::Features, modules, visuales, HudProtocol};
        use std::collections::HashSet;

        struct Restablecer;
        impl Drop for Restablecer {
            fn drop(&mut self) {
                modules::actualizar_puente(None);
            }
        }
        let _restablecer = Restablecer;
        // Private 1.8.9 world with all supported adapters. The historical
        // No Hurt Cam bit is reserved and is never offered by this agent.
        modules::actualizar_puente(Some(Features {
            silent: true,
            sprint: true,
            no_jump_delay: true,
            hud: HudProtocol::Detailed,
            modules: Some(!modules::extension("no_hurt_cam")),
            ..Default::default()
        }));
        for (w, h) in [(320, 320), (854, 480)] {
            let mut st = estado_con_menu(w, h);
            let lp = layout_panel(w, h);
            let mut vistos = HashSet::new();
            let mut disponibles = [0usize; Categoria::TODAS.len()];
            for tab in Categoria::TODAS.into_iter().skip(1) {
                let boton = lp.pestanas[tab.indice()];
                clic_abajo(&mut st, w, h, boton.l + 4, boton.t + 4);
                assert_eq!(st.pestana, tab);
                loop {
                    let scroll = st.scroll;
                    let lista = layout_modulos_pagina(&lp, tab, scroll, None, &st.config, false);
                    for fila in &lista.filas {
                        let i = fila.indice;
                        let m = &modules::MODULOS[i];
                        let id = m.id;
                        let (x, y) = (fila.caja.l + 10, (fila.caja.t + fila.caja.b) / 2);
                        if !lista.area_lista.contiene(x, y) || !vistos.insert(i) {
                            continue;
                        }
                        let activo = st.config.modulo_activo(i);
                        assert!(clic_derecho(&mut st, w, h, x, y), "{id} {w}x{h}");
                        assert_eq!(st.modulo_seleccionado, Some(i), "{id}");
                        assert_eq!(st.config.modulo_activo(i), activo, "{id}");
                        let detalle =
                            layout_modulos_pagina(&lp, tab, 0, Some(i), &st.config, false);
                        let hit = |c: crate::grafico::Caja| {
                            hit_test_menu(
                                w,
                                h,
                                tab,
                                0,
                                Some(i),
                                &st.config,
                                false,
                                (c.l + c.r) / 2,
                                (c.t + c.b) / 2,
                            )
                        };
                        let ops = visuales::opciones(id);
                        assert_eq!(detalle.visuales.len(), ops.len(), "{id}");
                        if st.config.modulo_disponible(i) {
                            disponibles[tab.indice()] += 1;
                            for (n, &c) in detalle.preferencias.iter().enumerate() {
                                if (n == 1 && matches!(id, "gui" | "mod_overlay"))
                                    || (n == 2 && id == "gui")
                                {
                                    assert_eq!(c.ancho(), 0);
                                } else {
                                    assert!(c.ancho() > 0 && c.t >= detalle.area_lista.b);
                                    assert_eq!(
                                        hit(c),
                                        Some(Hover::Preferencia(n)),
                                        "{id} {n} {w}x{h}"
                                    );
                                }
                            }
                            let (zona, esperado) = match id {
                                "aim_assist" => (detalle.aim_modos[0], Hover::AimModo(0)),
                                "auto_clicker" => (detalle.activacion_hold, Hover::AutoClickerHold),
                                "jump_reset" => {
                                    (detalle.jump_reset_sliders[0], Hover::JumpResetSlider(0))
                                }
                                _ => {
                                    assert!(!ops.is_empty(), "{id} missing controls");
                                    (ops[0].zona(detalle.visuales[0]), Hover::Visual(0))
                                }
                            };
                            assert_eq!(hit(zona), Some(esperado), "{id} {w}x{h}");
                        } else {
                            assert!(ops.is_empty() && !activo, "{id}");
                            assert!(detalle.preferencias.iter().all(|c| c.ancho() == 0));
                            assert_eq!(hit(detalle.interruptor), None, "{id}");
                            assert!(!st.config.alternar_modulo(i), "{id}");
                            let aviso = if id == "no_hurt_cam" {
                                "Lunar"
                            } else {
                                "not implemented"
                            };
                            assert!(m.detalle_estado().contains(aviso), "{id}");
                        }
                        assert!(clic_derecho(&mut st, w, h, x, y), "{id}");
                        assert_eq!(st.modulo_seleccionado, None, "{id}");
                        assert_eq!(st.scroll, scroll, "{id}");
                    }
                    if !rueda(&mut st, -120, w, h) {
                        break;
                    }
                }
            }
            assert_eq!(vistos.len(), modules::MODULOS.len());
            assert_eq!(disponibles, [0, 4, 13, 6, 4, 6, 7]);
            assert_eq!(vistos.len() - disponibles.iter().sum::<usize>(), 29);
        }
    }

    fn abrir_modulo(st: &mut Estado, w: i32, h: i32, id: &str) {
        let indice = indice_por_id(id).unwrap();
        let mp = layout_modulos_pagina(
            &layout_panel(w, h),
            st.pestana,
            st.scroll,
            st.modulo_seleccionado,
            &st.config,
            st.ritmo,
        );
        let fila = mp.filas.iter().find(|f| f.indice == indice).unwrap().caja;
        assert!(clic_derecho(st, w, h, fila.l + 8, fila.t + 8));
        assert_eq!(st.modulo_seleccionado, Some(indice));
    }

    #[test]
    fn la_apertura_del_aro_termina_y_cede_al_arrastre() {
        let (w, h) = (854, 480);
        let mut st = estado_con_menu(w, h);
        st.pestana = Categoria::Combat;
        abrir_modulo(&mut st, w, h, "auto_clicker");
        let inicio = st.inicio_aro.unwrap();
        assert_eq!(st.progreso_aro(inicio), 0.0);
        let mitad = inicio + DURACION_ARO / 2;
        assert!(st.animar_aro(mitad));
        assert!((0.0..1.0).contains(&st.progreso_aro(mitad)));
        let fin = inicio + DURACION_ARO;
        assert!(st.animar_aro(fin));
        assert_eq!(st.progreso_aro(fin), 1.0);
        assert!(!st.animar_aro(fin + Duration::from_millis(16)));

        volver_a_lista(&mut st);
        abrir_modulo(&mut st, w, h, "auto_clicker");
        let mp = layout_modulos_pagina(
            &layout_panel(w, h),
            st.pestana,
            0,
            st.modulo_seleccionado,
            &st.config,
            false,
        );
        clic_abajo(&mut st, w, h, mp.cps.l + 4, mp.cps.t + 4);
        assert!(st.slider.is_some());
        assert!(!st.animar_aro(Instant::now()));
        assert_eq!(st.progreso_aro(Instant::now()), 1.0);
    }

    #[test]
    fn clic_en_fila_hud_alterna_el_elemento_y_pide_guardar() {
        let (w, h) = (1280, 720);
        let mut st = estado_con_menu(w, h);
        let lp = layout_panel(w, h);
        let hp = layout_hud_pagina(&lp, 0);
        let fila = hp.filas[2];
        let efecto = clic_abajo(&mut st, w, h, fila.l + 10, fila.t + 10);
        assert!(efecto.guardar);
        assert!(!efecto.cerrar_menu);
        assert!(!st.config.keystrokes);
        assert!(st.config.watermark && st.config.arraylist);
        // Clic en un color de la paleta.
        let muestra = hp.muestras[2];
        let efecto = clic_abajo(&mut st, w, h, muestra.l + 4, muestra.t + 4);
        assert!(efecto.guardar);
        assert_eq!(st.config.acento, PALETA[2].0);
        // Clic en la pestaña Combat.
        let pestana = lp.pestanas[Categoria::Combat.indice()];
        clic_abajo(&mut st, w, h, pestana.l + 4, pestana.t + 4);
        assert_eq!(st.pestana, Categoria::Combat);
    }

    #[test]
    fn clic_alterna_auto_clicker_y_pide_guardar() {
        let (w, h) = (1280, 720);
        let mut st = estado_con_menu(w, h);
        st.pestana = Categoria::Combat;
        let lp = layout_panel(w, h);
        let mp = layout_modulos_pagina(
            &lp,
            Categoria::Combat,
            0,
            st.modulo_seleccionado,
            &st.config,
            st.ritmo,
        );
        let auto = indice_por_id("auto_clicker").unwrap();
        let fila = mp
            .filas
            .iter()
            .find(|f| f.indice == auto)
            .expect("Auto Clicker visible en Combat");
        let interruptor = crate::grafico::caja_interruptor(fila.caja);
        let (x, y) = (
            (interruptor.l + interruptor.r) / 2,
            (interruptor.t + interruptor.b) / 2,
        );
        let efecto = clic_abajo(&mut st, w, h, x, y);
        assert!(efecto.guardar);
        assert!(st.config.modulo_activo(auto));
        let efecto = clic_abajo(&mut st, w, h, x, y);
        assert!(efecto.guardar);
        assert!(!st.config.modulo_activo(auto));
        // Un clic fuera del panel lo cierra.
        let efecto = clic_abajo(&mut st, w, h, 4, 4);
        assert!(efecto.cerrar_menu);
        assert!(!st.menu_abierto);
    }

    #[test]
    fn seleccion_aim_pendiente_permite_ajustes_sin_activar_el_modulo() {
        let (w, h) = (1280, 720);
        let mut st = estado_con_menu(w, h);
        st.pestana = Categoria::Combat;
        let aim = indice_por_id("aim_assist").unwrap();
        let lp = layout_panel(w, h);
        let lista = layout_modulos_pagina(&lp, st.pestana, 0, None, &st.config, st.ritmo);
        let fila = lista.filas.iter().find(|f| f.indice == aim).unwrap().caja;
        assert!(!clic_abajo(&mut st, w, h, fila.l + 8, fila.t + 8).guardar);
        assert_eq!(st.modulo_seleccionado, None);
        assert!(clic_derecho(&mut st, w, h, fila.l + 8, fila.t + 8));
        assert_eq!(st.modulo_seleccionado, Some(aim));
        assert_eq!(st.scroll, 0);
        assert!(!st.config.modulo_activo(aim));

        let mut pagina = layout_modulos_pagina(&lp, st.pestana, 0, Some(aim), &st.config, st.ritmo);
        assert!(pagina.filas.is_empty());
        let human = pagina.aim_modos[2];
        assert!(clic_abajo(&mut st, w, h, human.l + 4, human.t + 4).guardar);
        assert_eq!(st.config.aim_modo, ModoAim::Human);
        pagina = layout_modulos_pagina(&lp, st.pestana, 0, Some(aim), &st.config, st.ritmo);
        let pista = pagina.aim_sliders[5];
        let cy = (pista.t + pista.b) / 2;
        assert!(!clic_abajo(&mut st, w, h, (pista.l + pista.r) / 2, cy).guardar);
        assert_eq!(st.slider, Some(SLIDER_AIM_BASE + 5));
        assert!(movimiento(&mut st, w, h, pista.r + 20, cy));
        assert_eq!(st.config.aim_human.variacion_pct, RANGOS_AIM[5].1);
        assert!(soltar(&mut st));

        let normal = pagina.aim_modos[0];
        assert!(clic_abajo(&mut st, w, h, normal.l + 4, normal.t + 4).guardar);
        assert_eq!(st.config.aim_modo, ModoAim::Normal);
        assert_eq!(st.config.aim_human.variacion_pct, RANGOS_AIM[5].1);
        assert_eq!(st.config.aim_normal.variacion_pct, 0);
        assert!(
            !clic_abajo(
                &mut st,
                w,
                h,
                pagina.interruptor.l + 4,
                pagina.interruptor.t + 4
            )
            .guardar
        );
        assert!(!st.config.modulo_activo(aim));
        assert_eq!(st.modulo_seleccionado, Some(aim));

        let back = pagina.volver;
        assert!(!clic_abajo(&mut st, w, h, back.l + 4, back.t + 4).guardar);
        assert_eq!(st.modulo_seleccionado, None);
        abrir_modulo(&mut st, w, h, "auto_clicker");
        let auto = layout_modulos_pagina(
            &lp,
            st.pestana,
            0,
            st.modulo_seleccionado,
            &st.config,
            st.ritmo,
        );
        assert!(auto.cps.ancho() > 0 && auto.aim_modos[0].ancho() == 0);
    }

    #[test]
    fn silent_y_movimiento_requieren_un_puente_compatible() {
        struct Restablecer;
        impl Drop for Restablecer {
            fn drop(&mut self) {
                crate::modules::actualizar_puente(None);
            }
        }
        let _restablecer = Restablecer;
        let (w, h) = (1280, 720);
        let mut st = estado_con_menu(w, h);
        st.pestana = Categoria::Combat;
        abrir_modulo(&mut st, w, h, "aim_assist");
        let aim = indice_por_id("aim_assist").unwrap();
        let pagina = layout_modulos_pagina(
            &layout_panel(w, h),
            st.pestana,
            0,
            Some(aim),
            &st.config,
            false,
        );
        let switch = pagina.interruptor;
        let (x, y) = ((switch.l + switch.r) / 2, (switch.t + switch.b) / 2);
        assert!(!clic_abajo(&mut st, w, h, x, y).guardar);
        assert!(!st.config.modulo_activo(aim));

        assert!(crate::modules::actualizar_puente(Some(Default::default())));
        assert_eq!(
            hit_test_menu(w, h, st.pestana, 0, Some(aim), &st.config, false, x, y),
            Some(Hover::InterruptorModulo(aim))
        );
        assert!(clic_abajo(&mut st, w, h, x, y).guardar);
        assert!(st.config.modulo_activo(aim));

        let silent = pagina.aim_modos[1];
        assert!(clic_abajo(&mut st, w, h, silent.l + 4, silent.t + 4).guardar);
        assert_eq!(st.config.aim_modo, ModoAim::Silent);
        assert!(!st.config.modulo_activo(aim));
        assert!(!st.config.modulos[aim]);
        assert!(!clic_abajo(&mut st, w, h, x, y).guardar);
        assert!(!st.config.modulo_activo(aim));

        assert!(!st
            .config
            .modulo_disponible(indice_por_id("sprint").unwrap()));
        assert!(crate::modules::actualizar_puente(Some(
            crate::bridge::Features {
                silent: true,
                sprint: true,
                no_jump_delay: true,
                paused: false,
                modules: None,
                hud: crate::HudProtocol::Unsupported,
            }
        )));
        assert!(clic_abajo(&mut st, w, h, x, y).guardar);
        assert!(st.config.modulo_activo(aim));
        for id in ["sprint", "no_jump_delay"] {
            assert!(st.config.alternar_modulo(indice_por_id(id).unwrap()));
            assert!(st.config.activo(id));
        }
        let human = pagina.aim_modos[2];
        assert!(clic_abajo(&mut st, w, h, human.l + 4, human.t + 4).guardar);
        assert!(st.config.modulo_activo(aim));
        assert!(st.config.a_json().contains("\"mod_aim_assist\": true"));

        assert!(volver_a_lista(&mut st));
        st.pestana = Categoria::Move;
        abrir_modulo(&mut st, w, h, "jump_reset");
        let jump = indice_por_id("jump_reset").unwrap();
        let pagina = layout_modulos_pagina(
            &layout_panel(w, h),
            st.pestana,
            0,
            Some(jump),
            &st.config,
            false,
        );
        let switch = pagina.interruptor;
        let (x, y) = ((switch.l + switch.r) / 2, (switch.t + switch.b) / 2);
        assert!(clic_abajo(&mut st, w, h, x, y).guardar);
        assert!(st.config.modulo_activo(jump));
        assert!(st.config.a_json().contains("\"mod_jump_reset\": true"));
        assert!(crate::modules::actualizar_puente(None));
        assert!(!st.config.activo("sprint"));
        assert!(!st.config.activo("no_jump_delay"));
        assert!(!st.config.modulo_activo(aim));
        assert!(!st.config.modulo_activo(jump));
    }

    #[test]
    fn seleccion_jump_reset_pendiente_guarda_ajustes_sin_activar_el_modulo() {
        let (w, h) = (1280, 720);
        let mut st = estado_con_menu(w, h);
        st.pestana = Categoria::Move;
        abrir_modulo(&mut st, w, h, "jump_reset");
        let indice = indice_por_id("jump_reset").unwrap();
        let mp = layout_modulos_pagina(
            &layout_panel(w, h),
            st.pestana,
            0,
            Some(indice),
            &st.config,
            false,
        );
        let [chance, minimo, maximo, retraso, espera] = mp.jump_reset_sliders;
        let y = (chance.t + chance.b) / 2;
        assert!(!clic_abajo(&mut st, w, h, chance.l, y).guardar);
        assert_eq!(st.config.jump_reset_chance_pct, 0);
        assert!(movimiento(&mut st, w, h, (chance.l + chance.r) / 2, y));
        assert_eq!(st.config.jump_reset_chance_pct, 50);
        assert!(soltar(&mut st));

        let y = (maximo.t + maximo.b) / 2;
        clic_abajo(&mut st, w, h, maximo.l, y);
        assert_eq!(st.config.jump_reset_accuracy_max_pct, 0);
        assert_eq!(st.config.jump_reset_accuracy_min_pct, 0);
        assert!(soltar(&mut st));

        let y = (minimo.t + minimo.b) / 2;
        clic_abajo(&mut st, w, h, (minimo.l + minimo.r) / 2, y);
        assert_eq!(st.config.jump_reset_accuracy_min_pct, 50);
        assert_eq!(st.config.jump_reset_accuracy_max_pct, 50);
        assert!(movimiento(&mut st, w, h, minimo.l - 10, y));
        assert_eq!(st.config.jump_reset_accuracy_min_pct, 0);
        assert_eq!(st.config.jump_reset_accuracy_max_pct, 50);
        assert!(soltar(&mut st));

        let y = (espera.t + espera.b) / 2;
        assert!(!clic_abajo(&mut st, w, h, (espera.l + espera.r) / 2, y).guardar);
        assert_eq!(st.slider, Some(SLIDER_JUMP_RESET_BASE + 4));
        assert!(movimiento(&mut st, w, h, espera.r + 20, y));
        assert_eq!(st.config.jump_reset_max_wait_ms, RANGOS_JUMP_RESET[4].1);
        assert!(soltar(&mut st));

        let y = (retraso.t + retraso.b) / 2;
        assert!(!clic_abajo(&mut st, w, h, (retraso.l + retraso.r) / 2, y).guardar);
        assert!((990..=1010).contains(&st.config.jump_reset_delay_ms));
        assert!(soltar(&mut st));

        assert!(!clic_abajo(&mut st, w, h, espera.l, (espera.t + espera.b) / 2).guardar);
        assert_eq!(st.config.jump_reset_max_wait_ms, 0);
        assert_eq!(st.config.jump_reset_delay_ms, 0);
        assert!(soltar(&mut st));
        assert_eq!(Config::parsear(&st.config.a_json()), st.config);
        assert!(!st.config.modulo_activo(indice));
        assert!(!clic_abajo(&mut st, w, h, mp.interruptor.l + 4, mp.interruptor.t + 4,).guardar);
        assert!(!st.config.modulo_activo(indice));
    }

    #[test]
    fn pulsar_icono_de_ajustes_no_activa_el_modulo() {
        let (w, h) = (854, 480);
        let mut st = estado_con_menu(w, h);
        st.pestana = Categoria::Combat;
        let auto = indice_por_id("auto_clicker").unwrap();
        let pagina =
            layout_modulos_pagina(&layout_panel(w, h), st.pestana, 0, None, &st.config, false);
        let fila = pagina.filas.iter().find(|f| f.indice == auto).unwrap().caja;
        let antes = st.config.a_json();
        assert!(!clic_abajo(&mut st, w, h, fila.r - 65, (fila.t + fila.b) / 2).guardar);
        assert_eq!(st.modulo_seleccionado, Some(auto));
        assert_eq!(antes, st.config.a_json());
    }

    #[test]
    fn clic_derecho_abre_vista_y_otro_clic_derecho_vuelve_a_lista() {
        let (w, h) = (1280, 720);
        let mut st = estado_con_menu(w, h);
        st.pestana = Categoria::Combat;
        let lp = layout_panel(w, h);
        let auto = indice_por_id("auto_clicker").unwrap();
        let lista = layout_modulos_pagina(&lp, st.pestana, 0, None, &st.config, st.ritmo);
        let fila = lista.filas.iter().find(|f| f.indice == auto).unwrap().caja;
        assert!(clic_derecho(&mut st, w, h, fila.l + 8, fila.t + 8));
        assert_eq!(st.modulo_seleccionado, Some(auto));
        let detalle = layout_modulos_pagina(&lp, st.pestana, 0, Some(auto), &st.config, st.ritmo);
        assert!(detalle.filas.is_empty() && detalle.cps.ancho() > 0);
        assert_eq!(st.scroll, 0);
        let (x, y) = (detalle.cps.l + 8, detalle.cps.t + 8);
        clic_abajo(&mut st, w, h, x, y);
        assert!(!clic_derecho(&mut st, w, h, x, y));
        assert_eq!(st.modulo_seleccionado, Some(auto));
        assert!(soltar(&mut st));
        assert!(clic_derecho(
            &mut st,
            w,
            h,
            detalle.area_lista.l + 2,
            detalle.area_lista.t + 2
        ));
        assert_eq!(st.modulo_seleccionado, None);
        assert_eq!(st.scroll, 0);
    }

    #[test]
    fn auto_clicker_rhythm_se_puede_recorrer_en_una_ventana_pequena() {
        let (w, h) = (320, 320);
        let mut st = estado_con_menu(w, h);
        st.pestana = Categoria::Combat;
        abrir_modulo(&mut st, w, h, "auto_clicker");
        let lp = layout_panel(w, h);
        let pagina = layout_modulos_pagina(
            &lp,
            st.pestana,
            0,
            st.modulo_seleccionado,
            &st.config,
            st.ritmo,
        );
        assert!(pagina.max_scroll > 0);
        let rhythm = pagina.ritmo[1];
        assert!(
            !clic_abajo(
                &mut st,
                w,
                h,
                (rhythm.l + rhythm.r) / 2,
                (rhythm.t + rhythm.b) / 2
            )
            .guardar
        );
        assert!(st.ritmo && st.scroll == 0);
        let pagina = layout_modulos_pagina(
            &lp,
            st.pestana,
            0,
            st.modulo_seleccionado,
            &st.config,
            st.ritmo,
        );
        assert_eq!(pagina.cps.ancho(), 0);
        let max = pagina.max_scroll;
        assert!(max > 0);
        while st.scroll < max {
            assert!(rueda(&mut st, -120, w, h));
        }
        let pagina = layout_modulos_pagina(
            &lp,
            st.pestana,
            st.scroll,
            st.modulo_seleccionado,
            &st.config,
            st.ritmo,
        );
        let fatiga = pagina.simular_agotamiento;
        let y = (fatiga.t + fatiga.b) / 2;
        assert!(pagina.area_lista.contiene((fatiga.l + fatiga.r) / 2, y));
        assert_eq!(
            hit_test_menu(
                w,
                h,
                st.pestana,
                st.scroll,
                st.modulo_seleccionado,
                &st.config,
                st.ritmo,
                (fatiga.l + fatiga.r) / 2,
                y
            ),
            Some(Hover::AutoClickerAgotamiento)
        );
        assert!(clic_abajo(&mut st, w, h, (fatiga.l + fatiga.r) / 2, y).guardar);
        assert!(st.config.auto_clicker_simular_agotamiento);
        let back = pagina.volver;
        assert!(!clic_abajo(&mut st, w, h, back.l + 4, back.t + 4).guardar);
        assert_eq!(st.modulo_seleccionado, None);
        assert!(!st.ritmo);
    }

    #[test]
    fn clic_derecho_en_interruptor_abre_opciones_sin_activar_modulo() {
        let (w, h) = (1280, 720);
        let mut st = estado_con_menu(w, h);
        st.pestana = Categoria::Combat;
        let lp = layout_panel(w, h);
        let auto = indice_por_id("auto_clicker").unwrap();
        let lista = layout_modulos_pagina(&lp, st.pestana, 0, None, &st.config, st.ritmo);
        let fila = lista.filas.iter().find(|f| f.indice == auto).unwrap().caja;
        let boton = crate::grafico::caja_interruptor(fila);
        assert!(clic_derecho(&mut st, w, h, boton.l + 2, boton.t + 2));
        assert_eq!(st.modulo_seleccionado, Some(auto));
        assert!(!st.config.modulo_activo(auto));
        let detalle = layout_modulos_pagina(&lp, st.pestana, 0, Some(auto), &st.config, st.ritmo);
        let boton = detalle.interruptor;
        assert!(
            clic_abajo(
                &mut st,
                w,
                h,
                (boton.l + boton.r) / 2,
                (boton.t + boton.b) / 2
            )
            .guardar
        );
        assert!(st.config.modulo_activo(auto));
        assert!(clic_derecho(
            &mut st,
            w,
            h,
            detalle.area_lista.l + 2,
            detalle.area_lista.t + 2
        ));
        assert_eq!(st.modulo_seleccionado, None);
        assert!(st.config.modulo_activo(auto));
    }

    #[test]
    fn volver_de_detalle_recupera_el_scroll_de_la_lista() {
        let (w, h) = (400, 385);
        let mut st = estado_con_menu(w, h);
        st.pestana = Categoria::Combat;
        assert!(rueda(&mut st, -120, w, h));
        let anterior = st.scroll;
        let lp = layout_panel(w, h);
        let lista = layout_modulos_pagina(&lp, st.pestana, anterior, None, &st.config, st.ritmo);
        let fila = lista
            .filas
            .iter()
            .rev()
            .find(|f| f.caja.b.min(lista.area_lista.b) - f.caja.t.max(lista.area_lista.t) >= 8)
            .unwrap();
        let y = (fila.caja.t + 4).max(lista.area_lista.t + 2);
        assert!(clic_derecho(&mut st, w, h, fila.caja.l + 8, y));
        assert_eq!(st.modulo_seleccionado, Some(fila.indice));
        assert_eq!(st.scroll_lista, anterior);
        assert_eq!(st.scroll, 0);
        let detalle = layout_modulos_pagina(
            &lp,
            st.pestana,
            0,
            st.modulo_seleccionado,
            &st.config,
            st.ritmo,
        );
        assert!(detalle.filas.is_empty());
        let back = detalle.volver;
        assert!(!clic_abajo(&mut st, w, h, back.l + 4, back.t + 4).guardar);
        assert_eq!(st.modulo_seleccionado, None);
        assert_eq!(st.scroll, anterior);
        assert!(!volver_a_lista(&mut st));
    }

    #[test]
    fn cerrar_desde_detalle_cierra_el_menu_y_resetea_interacciones() {
        let (w, h) = (1280, 720);
        let mut st = estado_con_menu(w, h);
        st.pestana = Categoria::Combat;
        abrir_modulo(&mut st, w, h, "auto_clicker");
        st.capturando_tecla_auto_clicker = true;
        let cerrar = layout_panel(w, h).cerrar;
        let efecto = clic_abajo(
            &mut st,
            w,
            h,
            (cerrar.l + cerrar.r) / 2,
            (cerrar.t + cerrar.b) / 2,
        );
        assert!(efecto.cerrar_menu);
        assert!(!st.menu_abierto && st.modulo_seleccionado.is_none());
        assert!(!st.capturando_tecla_auto_clicker && st.slider.is_none());
    }

    #[test]
    fn arrastrar_keystrokes_mueve_solo_su_posicion_y_guarda_al_soltar() {
        let (w, h) = (1280, 720);
        let mut st = estado_con_menu(w, h);
        // Keystrokes por defecto: (14, 720-14-114=592) .. (124, 706).
        clic_abajo(&mut st, w, h, 30, 650);
        assert_eq!(
            st.arrastre.map(|a| a.elemento),
            Some(ElementoHud::Keystrokes)
        );
        assert!(movimiento(&mut st, w, h, 330, 250));
        assert_eq!(st.config.pos_keystrokes, Posicion { x: 314, y: 192 });
        assert_eq!(st.config.pos_watermark, Posicion::AUTO);
        assert!(soltar(&mut st));
        assert!(st.arrastre.is_none());
        assert!(!soltar(&mut st));
    }

    #[test]
    fn un_clic_sin_desplazamiento_conserva_el_anclaje_del_hud() {
        let (w, h) = (1280, 720);
        let mut st = estado_con_menu(w, h);
        for elemento in [
            ElementoHud::Watermark,
            ElementoHud::ArrayList,
            ElementoHud::Keystrokes,
        ] {
            let caja = caja_elemento_hud(elemento, w, h, &st.config);
            let (x, y) = (caja.l + 8, caja.t + 8);
            let efecto = clic_abajo(&mut st, w, h, x, y);
            assert_eq!(st.arrastre.map(|a| a.elemento), Some(elemento));
            assert!(!efecto.guardar && !soltar(&mut st));
            assert_eq!(st.config.pos_hud(elemento.indice()), Posicion::AUTO);

            clic_abajo(&mut st, w, h, x, y);
            assert!(movimiento(&mut st, w, h, 640, 360));
            assert!(movimiento(&mut st, w, h, x, y));
            assert!(!soltar(&mut st));
            assert_eq!(st.config.pos_hud(elemento.indice()), Posicion::AUTO);
        }
    }

    #[test]
    fn el_editor_permite_agarrar_keystrokes_debajo_de_un_control() {
        let (w, h) = (1280, 720);
        let mut st = estado_con_menu(w, h);
        let hp = layout_hud_pagina(&layout_panel(w, h), 0);
        let (x, y) = (hp.filas[0].l + 5, hp.filas[0].t + 5);
        st.config.pos_keystrokes = Posicion { x: x - 4, y: y - 4 };

        // Con el menú visible la fila que cubre Keystrokes tiene prioridad.
        movimiento(&mut st, w, h, x, y);
        assert_eq!(st.hover, Some(Hover::FilaHud(0)));
        assert!(st.hover_hud.is_none());
        assert!(clic_abajo(&mut st, w, h, x, y).guardar);
        assert!(!st.config.watermark && st.arrastre.is_none());

        clic_abajo(&mut st, w, h, hp.editar.l + 4, hp.editar.t + 4);
        assert!(st.editando_hud && st.menu_abierto);
        movimiento(&mut st, w, h, x, y);
        assert_eq!(st.hover_hud, Some(ElementoHud::Keystrokes));
        assert!(st.hover.is_none());
        clic_abajo(&mut st, w, h, x, y);
        assert!(movimiento(&mut st, w, h, 640, 360));
        assert!(soltar(&mut st));
        assert_eq!(st.config.pos_keystrokes, Posicion { x: 636, y: 356 });
        assert!(st.editando_hud);

        // Clic sobre una fila oculta equivale a pulsar el fondo del editor.
        let efecto = clic_abajo(&mut st, w, h, x, y);
        assert!(!efecto.cerrar_menu && !efecto.guardar);
        assert!(st.menu_abierto && !st.editando_hud && !st.config.watermark);
        assert_eq!(cambiar_menu(&mut st, Some(false)), Some(false));
        assert_eq!(cambiar_menu(&mut st, Some(true)), Some(true));
        assert!(!st.editando_hud);
        let cfg = Config::parsear(&st.config.a_json());
        assert_eq!(cfg.pos_keystrokes, Posicion { x: 636, y: 356 });
    }

    #[test]
    fn salir_durante_el_arrastre_pide_guardar_solo_una_vez() {
        let (w, h) = (1280, 720);
        let mut st = estado_con_menu(w, h);
        st.editando_hud = true;
        let caja = caja_elemento_hud(ElementoHud::ArrayList, w, h, &st.config);
        clic_abajo(&mut st, w, h, caja.l + 5, caja.t + 10);
        assert!(movimiento(&mut st, w, h, 300, 300));
        assert!(volver_al_panel(&mut st));
        assert!(st.menu_abierto && !st.editando_hud && st.arrastre.is_none());
        assert_eq!(st.config.pos_arraylist, Posicion { x: 295, y: 290 });
        assert!(!soltar(&mut st));
    }

    #[test]
    fn restablecer_incluye_elementos_ocultos_y_conserva_el_resto_de_ajustes() {
        let (w, h) = (854, 480);
        let mut st = estado_con_menu(w, h);
        st.config.keystrokes = false;
        st.config.acento = PALETA[1].0;
        let original = st.config.clone();
        st.config.pos_keystrokes = Posicion { x: 150, y: 280 };
        st.config.pos_watermark = Posicion { x: 78, y: 82 };
        st.config.pos_arraylist = Posicion { x: 452, y: 124 };
        let boton = layout_hud_pagina(&layout_panel(w, h), 0).restablecer;
        let efecto = clic_abajo(&mut st, w, h, boton.l + 4, boton.t + 4);
        assert!(efecto.guardar);
        assert_eq!(st.config, original);
    }

    #[test]
    fn arrastrar_hud_no_puede_salirse_de_la_pantalla() {
        let (w, h) = (1280, 720);
        let mut st = estado_con_menu(w, h);
        let lp = layout_panel(w, h);
        let _ = lp;
        // Agarrar el watermark en su esquina por defecto (14,14)-(190,50).
        clic_abajo(&mut st, w, h, 20, 20);
        assert_eq!(
            st.arrastre.map(|a| a.elemento),
            Some(ElementoHud::Watermark)
        );
        movimiento(&mut st, w, h, 5000, 5000);
        assert_eq!(
            st.config.pos_watermark,
            Posicion {
                x: w - crate::hud::ANCHO_WATERMARK,
                y: h - crate::hud::ALTO_WATERMARK
            }
        );
        movimiento(&mut st, w, h, -100, -100);
        assert_eq!(st.config.pos_watermark, Posicion { x: 0, y: 0 });
        soltar(&mut st);
    }

    #[test]
    fn el_slider_actualiza_el_color_y_guarda_al_soltar() {
        let (w, h) = (1280, 720);
        let mut st = estado_con_menu(w, h);
        let lp = layout_panel(w, h);
        let hp = layout_hud_pagina(&lp, 0);
        let (fila, pista) = hp.sliders[0];
        let y = (fila.t + fila.b) / 2;
        let efecto = clic_abajo(&mut st, w, h, pista.l + (pista.ancho() / 2), y);
        assert!(!efecto.guardar);
        assert_eq!(st.slider, Some(0));
        assert!(st.config.acento.r > 120 && st.config.acento.r < 136);
        assert!(movimiento(&mut st, w, h, pista.r, y));
        assert_eq!(st.config.acento.r, 255);
        assert!(soltar(&mut st));
        assert_eq!(st.slider, None);
    }

    #[test]
    fn slider_hud_sigue_respondiendo_despues_de_desplazarse() {
        let (w, h) = (320, 320);
        let mut st = estado_con_menu(w, h);
        let lp = layout_panel(w, h);
        let max = layout_hud_pagina(&lp, 0).max_scroll;
        while st.scroll < max {
            assert!(rueda(&mut st, -120, w, h));
        }
        assert_eq!(st.scroll, max);
        let hp = layout_hud_pagina(&lp, st.scroll);
        let pista = hp.sliders[2].1;
        assert!(pista.t >= hp.area_lista.t && pista.b <= hp.area_lista.b);
        let y = (pista.t + pista.b) / 2;
        clic_abajo(&mut st, w, h, pista.l + 2, y);
        assert_eq!(st.slider, Some(2));
        assert!(!rueda(&mut st, 120, w, h));
        assert!(movimiento(&mut st, w, h, pista.r, y));
        assert_eq!(st.config.acento.b, 255);
        assert!(soltar(&mut st));
    }

    #[test]
    fn el_slider_cps_respeta_sus_limites_y_no_cambia_el_color() {
        let (w, h) = (1280, 720);
        let mut st = estado_con_menu(w, h);
        st.pestana = Categoria::Combat;
        abrir_modulo(&mut st, w, h, "auto_clicker");
        let pista = layout_modulos_pagina(
            &layout_panel(w, h),
            st.pestana,
            0,
            st.modulo_seleccionado,
            &st.config,
            st.ritmo,
        )
        .cps;
        let y = (pista.t + pista.b) / 2;
        let efecto = clic_abajo(&mut st, w, h, (pista.l + pista.r) / 2, y);
        assert_eq!(st.slider, Some(SLIDER_CPS));
        assert!(!efecto.guardar);
        assert!(movimiento(&mut st, w, h, pista.r + 50, y));
        assert_eq!(st.config.auto_clicker_cps, CPS_MAXIMO);
        assert!(movimiento(&mut st, w, h, pista.l - 50, y));
        assert_eq!(st.config.auto_clicker_cps, CPS_MINIMO);
        assert_eq!(st.config.acento, ACENTO_POR_DEFECTO);
        assert!(soltar(&mut st));
        assert!(!soltar(&mut st));
    }

    #[test]
    fn auto_clicker_cambia_modos_rango_y_tecla_desde_combat() {
        let (w, h) = (1280, 720);
        let mut st = estado_con_menu(w, h);
        st.pestana = Categoria::Combat;
        abrir_modulo(&mut st, w, h, "auto_clicker");
        let mp = layout_modulos_pagina(
            &layout_panel(w, h),
            st.pestana,
            0,
            st.modulo_seleccionado,
            &st.config,
            st.ritmo,
        );
        let centro = |c: crate::grafico::Caja| ((c.l + c.r) / 2, (c.t + c.b) / 2);

        let (x, y) = centro(mp.activacion_toggle);
        assert!(clic_abajo(&mut st, w, h, x, y).guardar);
        assert_eq!(
            st.config.auto_clicker_activacion,
            ActivacionAutoClicker::Toggle
        );
        let (x, y) = centro(mp.cps_range);
        assert!(clic_abajo(&mut st, w, h, x, y).guardar);
        assert_eq!(st.config.auto_clicker_cps_modo, CpsAutoClicker::Range);

        let mp = layout_modulos_pagina(
            &layout_panel(w, h),
            st.pestana,
            st.scroll,
            st.modulo_seleccionado,
            &st.config,
            st.ritmo,
        );
        let (_, y) = centro(mp.cps_max);
        clic_abajo(&mut st, w, h, mp.cps_max.r - 1, y);
        assert_eq!(st.config.auto_clicker_max_cps, CPS_MAXIMO);
        assert!(soltar(&mut st));
        let (_, y) = centro(mp.cps);
        clic_abajo(&mut st, w, h, mp.cps.r - 1, y);
        assert_eq!(st.config.auto_clicker_min_cps, CPS_MAXIMO);
        assert!(soltar(&mut st));

        let (x, y) = centro(mp.tecla);
        assert!(!clic_abajo(&mut st, w, h, x, y).guardar);
        assert!(st.capturando_tecla_auto_clicker);
        assert!(!st.registrar_tecla_auto_clicker(0xa1));
        assert!(st.capturando_tecla_auto_clicker);
        assert!(st.registrar_tecla_auto_clicker(0x47));
        assert_eq!(st.config.auto_clicker_key, 0x47);
        assert!(!st.capturando_tecla_auto_clicker);
        clic_abajo(&mut st, w, h, x, y);
        assert!(cambiar_menu(&mut st, Some(false)).is_some());
        assert!(!st.capturando_tecla_auto_clicker);
    }

    #[test]
    fn auto_clicker_guarda_patron_aleatorio_y_agotamiento_desde_combat() {
        let (w, h) = (1280, 720);
        let mut st = estado_con_menu(w, h);
        st.pestana = Categoria::Combat;
        abrir_modulo(&mut st, w, h, "auto_clicker");
        let inicial = layout_modulos_pagina(
            &layout_panel(w, h),
            st.pestana,
            0,
            st.modulo_seleccionado,
            &st.config,
            st.ritmo,
        );
        let rhythm = inicial.ritmo[1];
        clic_abajo(
            &mut st,
            w,
            h,
            (rhythm.l + rhythm.r) / 2,
            (rhythm.t + rhythm.b) / 2,
        );
        assert!(st.ritmo);
        let mp = layout_modulos_pagina(
            &layout_panel(w, h),
            st.pestana,
            0,
            st.modulo_seleccionado,
            &st.config,
            st.ritmo,
        );
        let centro = |c: crate::grafico::Caja| ((c.l + c.r) / 2, (c.t + c.b) / 2);

        let (x, y) = centro(mp.patron_jitter);
        assert!(clic_abajo(&mut st, w, h, x, y).guardar);
        assert_eq!(st.config.auto_clicker_patron, PatronClic::Jitter);
        assert!(!clic_abajo(&mut st, w, h, x, y).guardar);

        let (x, y) = centro(mp.randomize);
        assert!(clic_abajo(&mut st, w, h, x, y).guardar);
        assert!(st.config.auto_clicker_randomize);

        let (x, y) = centro(mp.simular_agotamiento);
        assert!(clic_abajo(&mut st, w, h, x, y).guardar);
        assert!(st.config.auto_clicker_simular_agotamiento);

        let cfg = Config::parsear(&st.config.a_json());
        assert_eq!(cfg.auto_clicker_patron, PatronClic::Jitter);
        assert!(cfg.auto_clicker_randomize && cfg.auto_clicker_simular_agotamiento);

        let (x, y) = centro(mp.patron_regular);
        assert!(clic_abajo(&mut st, w, h, x, y).guardar);
        assert_eq!(st.config.auto_clicker_patron, PatronClic::Regular);
    }

    #[test]
    fn la_rueda_desplaza_solo_paginas_con_desbordamiento() {
        let (w, h) = (400, 385);
        let mut st = estado_con_menu(w, h);
        st.pestana = Categoria::Hud;
        assert!(rueda(&mut st, -120, w, h));
        assert_eq!(st.scroll, (2 * PASO_MODULO) as usize);
        st.scroll = 0;
        st.pestana = Categoria::Utility;
        assert!(rueda(&mut st, -120, w, h));
        assert_eq!(st.scroll, (2 * PASO_MODULO) as usize);
        let max = layout_modulos_pagina(
            &layout_panel(w, h),
            Categoria::Utility,
            0,
            st.modulo_seleccionado,
            &st.config,
            st.ritmo,
        )
        .max_scroll;
        assert!(max >= 2);
        while st.scroll < max {
            assert!(rueda(&mut st, -120, w, h));
        }
        assert_eq!(st.scroll, max);
        assert!(!rueda(&mut st, -120, w, h));
        assert!(rueda(&mut st, 120, w, h));
        assert_eq!(st.scroll, max.saturating_sub((2 * PASO_MODULO) as usize));
        // Cambiar de pestaña reinicia el desplazamiento.
        st.pestana = Categoria::Hud;
        let lp = layout_panel(w, h);
        let pestana = lp.pestanas[Categoria::Visual.indice()];
        clic_abajo(&mut st, w, h, pestana.l + 2, pestana.t + 2);
        assert_eq!(st.pestana, Categoria::Visual);
        assert_eq!(st.scroll, 0);
    }
}
