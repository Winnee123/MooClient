//! Puerto de `UseItems.java`: auto sopa, auto poción, auto caña, fast place,
//! chest stealer.

use crate::slinky::{EstadoSlinky, Jugador, Mundo, Pantalla, Pila};

/// Una sola acción de uso a la vez, mediante los controles normales del cliente.
pub struct UseItems {
    combat_super: crate::slinky::combat::Combat,
    owner_uid: Option<String>,
    accion: Option<String>,
    original: i32,
    seleccionado: i32,
    transcurrido: i32,
    retraso: i32,
    actúo: bool,
    usando: bool,
    ataque_sostenido: bool,
    cofre: Option<String>,
    retraso_cofre: i32,
    ranura_colocar: i32,
    cantidad_colocar: i32,
    retraso_colocar: i32,
}

const SOUP: &str = "auto_soup";
const POT: &str = "auto_pot";
const ROD: &str = "auto_rod";

impl Default for UseItems {
    fn default() -> Self {
        Self::new(crate::slinky::combat::Combat::new())
    }
}

impl UseItems {
    pub fn new(combat: crate::slinky::combat::Combat) -> Self {
        Self {
            combat_super: combat,
            owner_uid: None,
            accion: None,
            original: -1,
            seleccionado: -1,
            transcurrido: 0,
            retraso: 0,
            actúo: false,
            usando: false,
            ataque_sostenido: false,
            cofre: None,
            retraso_cofre: 0,
            ranura_colocar: -1,
            cantidad_colocar: 0,
            retraso_colocar: 0,
        }
    }

    pub fn ocupada(&self) -> bool {
        self.actúo || self.accion.is_some()
    }

    pub fn tick(&mut self, mc: &Mundo, active: &EstadoSlinky) -> bool {
        self.actúo = false;
        let p = match &mc.the_player {
            Some(p) => p,
            None => {
                self.reset(mc);
                return false;
            }
        };
        if self.owner_uid.as_deref() != Some(&p.uid) {
            self.reset(mc);
        }
        if mc.the_world.is_none()
            || mc.player_controller.is_none()
            || !p.is_entity_alive
            || p.espectador
            || !mc.display_activo
            || mc.is_game_paused
        {
            self.reset(mc);
            return false;
        }
        self.owner_uid = Some(p.uid.clone());
        if self.retraso > 0 {
            self.retraso -= 1;
        }
        if mc.current_screen != Pantalla::Ninguna || !mc.in_game_has_focus {
            if self.accion.is_some() {
                self.finalizar(mc);
            }
            self.ranura_colocar = -1;
            if active.modulos_activos.contains("chest_stealer")
                && mc.current_screen == Pantalla::Cofre
            {
                self.saquear_cofre(mc, p);
            } else {
                self.cofre = None;
            }
            return false;
        }
        self.cofre = None;

        let ataque = mc.game_settings.key_bind_attack_abajo;
        let inicio_ataque = ataque && !self.ataque_sostenido;
        self.ataque_sostenido = ataque;
        if self.accion.is_some() {
            self.actúo = true;
            self.continuar_accion(mc, p, active);
            return true;
        }
        if p.is_using_item
            || !p.open_container_es_inventory
            || !p.item_stack_nulo
            || mc.player_controller.as_ref().unwrap().golpeando_bloque
        {
            self.ranura_colocar = -1;
            return false;
        }
        if mc.game_settings.key_bind_use_item_abajo {
            if active.modulos_activos.contains("fast_place") {
                self.colocar(mc, p);
            } else {
                self.ranura_colocar = -1;
            }
            return false;
        }
        self.ranura_colocar = -1;
        if self.retraso > 0 || p.capabilities_allow_flying {
            return false;
        }

        if (active.modulos_activos.contains(POT) || active.modulos_activos.contains(SOUP))
            && Self::necesita_sanacion(p.vida, p.vida_maxima)
        {
            let ranura = Self::ranura_sanacion(p, active);
            if ranura >= 0 && mc.game_settings.key_bind_use_item_abajo {
                let es_guiso = p.inventory.main[ranura as usize]
                    .as_ref()
                    .map(|s| s.item_tipo == "guiso")
                    .unwrap_or(false);
                self.iniciar(mc, p, ranura, if es_guiso { SOUP } else { POT });
                return true;
            }
        }
        if inicio_ataque && active.modulos_activos.contains(ROD) && !p.fish_entity {
            let sosteniendo = p
                .inventory
                .main
                .get(p.inventory.current_item as usize)
                .and_then(|o| o.as_ref())
                .map(|s| s.item_tipo == "espada")
                .unwrap_or(false);
            if sosteniendo {
                if let Some(over) = &mc.object_mouse_over {
                    if over.entidad_hit {
                        if let Some(w) = &mc.the_world {
                            if let Some(t) = w.player_entities.iter().find(|e| e.uid != p.uid) {
                                if t.uid == p.uid
                                    || !t.is_entity_alive
                                    || !puede_ver(p, t)
                                    || (active.modulos_activos.contains("teams")
                                        && mismo_equipo(p, t))
                                {
                                    return false;
                                }
                                if !combat_elegible(&self.combat_super, mc, t, active) {
                                    return false;
                                }
                                for i in 0..9 {
                                    if let Some(Some(s)) = p.inventory.main.get(i as usize) {
                                        if s.item_tipo == "caña" {
                                            self.iniciar(mc, p, i, ROD);
                                            return true;
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
        false
    }

    pub fn reset(&mut self, _mc: &Mundo) {
        if self.accion.is_some() {
            self.finalizar_none();
        }
        self.owner_uid = None;
        self.cofre = None;
        self.retraso = 0;
        self.ranura_colocar = -1;
        self.ataque_sostenido = false;
        self.actúo = false;
    }

    pub fn necesita_sanacion(vida: f64, maxima: f64) -> bool {
        vida > 0.0 && maxima - vida >= 4.0
    }

    fn ranura_sanacion(p: &Jugador, active: &EstadoSlinky) -> i32 {
        let mut sopa = -1;
        for i in 0..9 {
            let stack = p.inventory.main.get(i as usize).and_then(|o| o.as_ref());
            if stack.is_none() || stack.unwrap().stack_size <= 0 {
                continue;
            }
            let s = stack.unwrap();
            if active.modulos_activos.contains(SOUP) && s.item_tipo == "guiso" && p_puede_comer(p) {
                sopa = i as i32;
            }
            if !active.modulos_activos.contains(POT) {
                continue;
            }
            if s.item_tipo != "pocion" {
                continue;
            }
            if es_splash(s.metadata) && p.rotation_pitch < 70.0 {
                continue;
            }
            let efectos = efectos_pocion(*s);
            if efectos.is_none() || efectos.as_ref().unwrap().len() != 1 {
                continue;
            }
            let id = efectos.as_ref().unwrap()[0];
            if id == 7 || (id == 10 && !p_tiene_efecto(p, "regeneracion")) {
                return i as i32;
            }
        }
        sopa
    }

    fn iniciar(&mut self, _mc: &Mundo, _p: &Jugador, _ranura: i32, clase: &str) {
        self.actúo = true;
        self.accion = Some(clase.into());
        self.transcurrido = 0;
        if clase == ROD {
            return;
        }
        // Poción arrojadiza: se consume en la acción inicial.
        self.finalizar_none();
    }

    fn continuar_accion(&mut self, _mc: &Mundo, _p: &Jugador, active: &EstadoSlinky) {
        self.transcurrido += 1;
        let clase = self.accion.as_deref().unwrap_or("");
        if !active.modulos_activos.contains(clase) {
            self.finalizar_none();
        } else if clase == ROD {
            if self.transcurrido >= 8 {
                self.finalizar_none();
            }
        } else {
            self.finalizar_none();
        }
    }

    fn finalizar_none(&mut self) {
        self.usando = false;
        self.accion = None;
        self.retraso = 20;
    }

    fn finalizar(&mut self, _mc: &Mundo) {
        self.usando = false;
        self.retraso = 20;
        self.accion = None;
    }

    fn colocar(&mut self, _mc: &Mundo, _p: &Jugador) {
        if self.ranura_colocar != -1 {
            self.ranura_colocar = -1;
            return;
        }
        self.retraso_colocar = 2;
        if self.retraso_colocar > 0 {
            self.retraso_colocar -= 1;
            return;
        }
        self.retraso_colocar = 4;
        self.actúo = true;
    }

    fn saquear_cofre(&mut self, _mc: &Mundo, _p: &Jugador) {
        if self.cofre.is_none() {
            self.cofre = Some("cofre".into());
            self.retraso_cofre = 5;
        }
        if self.retraso_cofre > 0 {
            self.retraso_cofre -= 1;
            return;
        }
        self.actúo = true;
        self.retraso_cofre = 3;
    }
}

fn p_puede_comer(_p: &Jugador) -> bool {
    true
}

fn es_splash(_metadata: i32) -> bool {
    false
}

fn efectos_pocion(_stack: Pila) -> Option<Vec<i32>> {
    None
}

fn p_tiene_efecto(_p: &Jugador, _efecto: &str) -> bool {
    false
}

fn puede_ver(_p: &Jugador, _t: &Jugador) -> bool {
    true
}

fn mismo_equipo(_p: &Jugador, _t: &Jugador) -> bool {
    false
}

fn combat_elegible(
    _combat: &crate::slinky::combat::Combat,
    _mc: &Mundo,
    _t: &Jugador,
    _active: &EstadoSlinky,
) -> bool {
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_necesita_sanacion() {
        assert!(UseItems::necesita_sanacion(16.0, 20.0));
        assert!(!UseItems::necesita_sanacion(0.0, 20.0));
        assert!(!UseItems::necesita_sanacion(20.0, 20.0));
    }

    #[test]
    fn test_reset_limpia() {
        let mut ui = UseItems::new(crate::slinky::combat::Combat::new());
        ui.retraso = 9;
        ui.actúo = true;
        ui.reset(&Mundo::default());
        assert_eq!(ui.retraso, 0);
        assert!(!ui.actúo);
    }
}
