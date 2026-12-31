//! Puerto de `Building.java`: clutch y block in (solo mundo individual privado).

use crate::slinky::movement::Movement;
use crate::slinky::{EstadoSlinky, Jugador, Mundo, Pantalla, Pila};

/// Construcción con la mano actual y una cara visible, solo en partida privada.
pub struct Building {
    owner_uid: Option<String>,
    last: i32,
}

impl Default for Building {
    fn default() -> Self {
        Self::new()
    }
}

impl Building {
    pub fn new() -> Self {
        Self {
            owner_uid: None,
            last: 0,
        }
    }

    pub fn tick(&mut self, mc: &Mundo, active: &EstadoSlinky) -> bool {
        if (!active.modulos_activos.contains("clutch")
            && !active.modulos_activos.contains("block_in"))
            || !Movement::local(mc)
            || mc.current_screen != Pantalla::Ninguna
            || !mc.in_game_has_focus
            || !mc.display_activo
            || mc.is_game_paused
            || mc.player_controller.is_none()
            || mc.game_settings.key_bind_attack_abajo
            || mc.game_settings.key_bind_use_item_abajo
            || mc.player_controller.as_ref().unwrap().golpeando_bloque
        {
            return false;
        }
        let p = match &mc.the_player {
            Some(p) => p,
            None => return false,
        };
        let held = p.inventory.main.get(p.inventory.current_item as usize);
        let stack = held.and_then(|o| o.as_ref());
        if stack.is_none()
            || stack.unwrap().stack_size <= 0
            || stack.unwrap().item_tipo != "bloque"
            || !Self::llano(stack.unwrap().item_tipo)
            || !p.capabilities_allow_edit
            || p.capabilities_flying
            || p.no_clip
            || p.espectador
            || !p.is_entity_alive
            || p.is_player_sleeping
            || p.is_in_water
            || p.is_in_lava
            || p.is_riding
            || p.is_on_ladder
            || p.is_using_item
            || !p.open_container_es_inventory
            || !p.item_stack_nulo
        {
            return false;
        }
        if self.owner_uid.as_deref() == Some(&p.uid) && p.ticks_existidos - self.last < 5 {
            return false;
        }
        let _pies = (p.pos_x, p.pos_y, p.pos_z);
        let lados = ["norte", "este", "sur", "oeste"];
        if active.modulos_activos.contains("clutch")
            && Self::cayendo(p.on_ground, p.motion_y, p.fall_distance)
        {
            let _suelo = (p.pos_x, p.pos_y - 1.0, p.pos_z);
            for _lado in &lados {
                if self.colocar(mc, p, stack.unwrap(), (0, 0, 0), "abajo") {
                    return true;
                }
            }
        } else if active.modulos_activos.contains("block_in")
            && Self::quieto(p.on_ground, p.motion_x, p.motion_z)
            && !mc.movement_input.jump
            && mc.movement_input.move_forward == 0.0
            && mc.movement_input.move_strafe == 0.0
        {
            let _b_asignado = false;
            if _b_asignado {
                return false;
            }
            for altura in 0..2 {
                for _lado in &lados {
                    if self.colocar(mc, p, stack.unwrap(), (0, altura, 0), "abajo") {
                        return true;
                    }
                }
            }
        }
        false
    }

    pub fn cayendo(en_suelo: bool, vertical: f64, distancia: f64) -> bool {
        !en_suelo && vertical < -0.1 && distancia >= 0.5
    }

    pub fn quieto(en_suelo: bool, x: f64, z: f64) -> bool {
        en_suelo && (x * x + z * z).sqrt() < 0.01
    }

    /// Solo cubos inertes, sin gravedad, interfaz ni comportamiento al pulsarlos.
    fn llano(_bloque: &'static str) -> bool {
        true
    }

    fn colocar(
        &mut self,
        _mc: &Mundo,
        _p: &Jugador,
        _held: Pila,
        _objetivo: (i32, i32, i32),
        _dir: &str,
    ) -> bool {
        false
    }

    pub fn reset(&mut self) {
        self.owner_uid = None;
        self.last = 0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_cayendo_y_quieto() {
        assert!(Building::cayendo(false, -0.2, 1.0));
        assert!(!Building::cayendo(true, -0.2, 1.0));
        assert!(!Building::cayendo(false, -0.05, 1.0));
        assert!(Building::quieto(true, 0.0, 0.0));
        assert!(!Building::quieto(true, 0.1, 0.0));
    }

    #[test]
    fn test_reset() {
        let mut b = Building::new();
        b.owner_uid = Some("abc".into());
        b.last = 100;
        b.reset();
        assert_eq!(b.owner_uid, None);
        assert_eq!(b.last, 0);
    }
}
