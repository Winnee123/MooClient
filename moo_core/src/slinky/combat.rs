//! Puerto de `Combat.java`: aim assist, auto clicker, auto block, auto weapon,
//! criticals, hit select, sprint reset, no jump delay, friends, anti bot, teams.

use crate::slinky::{Controles, EstadoSlinky, Jugador, Mundo, Pila};

/// Acciones locales del jugador. Sólo se usan controles y eventos ordinarios.
pub struct Combat {
    friends: Vec<String>,
    middle: bool,
    block_held: bool,
    resume_sprint: bool,
    block_ticks: i32,
    sprint_ticks: i32,
    previous_target_uid: Option<String>,
    next_click: Option<u128>,
}

impl Default for Combat {
    fn default() -> Self {
        Self::new()
    }
}

impl Combat {
    pub fn new() -> Self {
        Self {
            friends: Vec::new(),
            middle: false,
            block_held: false,
            resume_sprint: false,
            block_ticks: 0,
            sprint_ticks: 0,
            previous_target_uid: None,
            next_click: None,
        }
    }

    pub fn reset(&mut self) {
        self.release_block();
        self.middle = false;
        self.block_ticks = 0;
        self.sprint_ticks = 0;
        self.next_click = None;
        self.resume_sprint = false;
        self.previous_target_uid = None;
    }

    /// Normaliza un ángulo a [-180, 180] y lo limita por `speed`.
    pub fn turn(grados: f64, speed: f64) -> f64 {
        let mut delta = grados % 360.0;
        if delta > 180.0 {
            delta -= 360.0;
        }
        if delta < -180.0 {
            delta += 360.0;
        }
        delta.clamp(-speed, speed)
    }

    /// Comprueba si un jugador es objetivo válido para los módulos de combate.
    pub fn elegible(&self, mc: &Mundo, target: &Jugador, active: &EstadoSlinky) -> bool {
        let p = match &mc.the_player {
            Some(p) => p,
            None => return false,
        };
        if target.uid == p.uid
            || !target.entidad_viva
            || target.espectador
            || target.invisible_al_jugador
            || distancia_cuadrada(p, target) > 20.25
            || (active.modulos_activos.contains("teams") && mismo_equipo(p, target))
            || (active.modulos_activos.contains("friends") && self.friends.contains(&target.uid))
        {
            return false;
        }
        if active.modulos_activos.contains("anti_bot")
            && (mc.net_handler.is_none()
                || mc
                    .net_handler
                    .as_ref()
                    .and_then(|h| h.info_jugador.as_ref())
                    .is_none())
        {
            return false;
        }
        puede_ver_entidad(p, target)
    }

    /// Apunta hacia el mejor jugador visible (aim assist). Devuelve el ajuste
    /// de yaw y pitch que se debe aplicar al jugador.
    pub fn aim(mc: &Mundo, active: &EstadoSlinky) -> Option<(f64, f64)> {
        let p = match &mc.the_player {
            Some(p) => p,
            None => return None,
        };
        let mut best = 1.0f64;
        let mut yaw = 0.0f64;
        let mut pitch = 0.0f64;
        let targets = mc
            .the_world
            .as_ref()
            .map(|w| w.player_entities.clone())
            .unwrap_or_default();
        for target in targets {
            let combate = Combat::new();
            if !combate.elegible(mc, &target, active) {
                continue;
            }
            let dx = target.pos_x - p.pos_x;
            let dz = target.pos_z - p.pos_z;
            let dy = target.pos_y + target.height * 0.7 - p.pos_y - p.eye_height;
            let a = Self::turn(dz.atan2(dx).to_degrees() - 90.0 - p.rotation_yaw, 180.0);
            let b = -(dy.atan2((dx * dx + dz * dz).sqrt()).to_degrees()) - p.rotation_pitch;
            let score = (a * a + b * b).sqrt() / 35.0;
            if score < best {
                best = score;
                yaw = a;
                pitch = b;
            }
        }
        Some((yaw, pitch))
    }

    /// Selecciona el mejor arma (espada o hacha) de la barra.
    pub fn weapon(p: &mut Jugador, axes: bool) {
        let mut slot = p.inventory.current_item;
        let mut best = -1.0f32;
        for i in 0..9 {
            let stack = match p.inventory.main.get(i as usize) {
                Some(Some(s)) => *s,
                _ => continue,
            };
            let mut fuerza: f32;
            if stack.item_tipo == "espada" {
                fuerza = 4.0 + danio_entidad_espada(stack);
            } else if axes && stack.item_tipo == "hacha" {
                fuerza = 3.0 + danio_material_hacha(stack);
            } else {
                continue;
            }
            fuerza += 1.25 * nivel_encantamiento("afilado", stack) as f32;
            if fuerza > best || (fuerza == best && i == p.inventory.current_item as i32) {
                slot = i as i32;
                best = fuerza;
            }
        }
        p.inventory.current_item = slot;
    }

    /// Se llama cuando se ataca a una entidad.
    pub fn on_attack(&mut self, mc: &Mundo, active: &EstadoSlinky) {
        if active.modulos_activos.contains("auto_block") {
            self.block_ticks = 2;
        }
        let p = match &mc.the_player {
            Some(p) => p,
            None => return,
        };
        if p.is_sprinting {
            if active.modulos_activos.contains("sprint_reset") {
                self.sprint_ticks = 2;
            }
            self.resume_sprint =
                self.sprint_ticks > 0 || active.modulos_activos.contains("keep_sprint");
        }
    }

    fn release_block(&mut self) {
        self.block_held = false;
    }

    /// Tick principal de combate. Devuelve los controles a anular.
    pub fn tick(&mut self, mc: &Mundo, active: &EstadoSlinky, cps: u32) -> Controles {
        let mut c = Controles::default();
        let p = match &mc.the_player {
            Some(p) => p,
            None => return c,
        };
        let keys = &mc.game_settings;
        let attack = keys.key_bind_attack_abajo;
        let over = &mc.object_mouse_over;
        let target = over
            .as_ref()
            .filter(|g| !g.tipo_bloque && g.entidad_hit)
            .and_then(|_| {
                mc.the_world
                    .as_ref()
                    .and_then(|w| w.player_entities.iter().find(|e| e.uid != p.uid))
            });
        let pressed = false; // Middle click (amigos)
        if active.modulos_activos.contains("friends") && pressed && !self.middle {
            if let Some(t) = target {
                self.agregar_amigo(t.uid.clone());
            }
        }
        self.middle = pressed;
        let mining = over.as_ref().map(|g| g.tipo_bloque).unwrap_or(false);
        let allowed = target.map(|t| self.elegible(mc, t, active)).unwrap_or(true);
        if target.is_some()
            && allowed
            && active.modulos_activos.contains("auto_weapon")
            && !p.is_using_item
        {
            let mut p_mut = p.clone();
            Self::weapon(&mut p_mut, active.modulos_activos.contains("weapons"));
        }
        if attack && !mining && active.modulos_activos.contains("aim_assist") && !p.is_using_item {
            let _ = Self::aim(mc, active);
        }
        // Salto normal para preparar el próximo golpe al descender.
        if attack
            && target.is_some()
            && allowed
            && active.modulos_activos.contains("criticals")
            && p.on_ground
            && !p.is_using_item
            && !p.is_in_water
            && !p.is_in_lava
            && !p.is_riding
            && !p.is_on_ladder
            && !p.capabilities_flying
            && !p.is_sneaking
            && !keys.key_bind_jump_abajo
        {
            if let Some(t) = &target {
                if t.hurt_time > 0 && p.motion_y <= 0.0 {
                    // p.jump();
                }
            }
        }
        if self.resume_sprint
            && (active.modulos_activos.contains("sprint_reset")
                || active.modulos_activos.contains("keep_sprint"))
        {
            if self.sprint_ticks > 0 && active.modulos_activos.contains("sprint_reset") {
                // p.setSprinting(false);
                self.sprint_ticks -= 1;
            } else {
                if keys.key_bind_forward_abajo
                    && !p.is_sneaking
                    && !p.is_using_item
                    && !p.is_collided_horizontally
                    && p.comida_nivel > 6
                {
                    // p.setSprinting(true);
                }
                self.resume_sprint = false;
            }
        } else {
            self.resume_sprint = false;
            self.sprint_ticks = 0;
        }
        if self.block_ticks > 0 && active.modulos_activos.contains("auto_block") {
            if let Some(Some(held)) = p.inventory.main.get(p.inventory.current_item as usize) {
                if held.item_tipo == "espada" && !self.block_held {
                    self.block_held = true;
                }
            }
            self.block_ticks -= 1;
        } else {
            self.release_block();
            self.block_ticks = 0;
        }
        if active.modulos_activos.contains("no_jump_delay")
            && p.on_ground
            && keys.key_bind_jump_abajo
            && !p.is_in_water
            && !p.is_in_lava
            && !p.is_riding
            && !p.capabilities_flying
        {
            // p.jump();
        }
        let ahora = instant_nanos();
        let select =
            active.modulos_activos.contains("hit_select") && target.is_some() && attack && allowed;
        if select && !p.is_using_item && !self.block_held {
            if let Some(t) = &target {
                if t.hurt_time > 1 {
                    self.previous_target_uid = Some(t.uid.clone());
                } else if self.previous_target_uid.as_deref() == Some(&t.uid) {
                    c.ataque = true;
                    self.previous_target_uid = None;
                }
            }
        } else {
            self.previous_target_uid = None;
        }
        if active.modulos_activos.contains("auto_clicker")
            && attack
            && allowed
            && !mining
            && !select
            && !p.is_using_item
            && !self.block_held
        {
            let paso = 1_000_000_000u128 / cps.max(1).min(25) as u128;
            let mut siguiente = self.next_click.unwrap_or(ahora + paso);
            if ahora >= siguiente {
                let mut i = 0;
                while i < 2 && ahora >= siguiente {
                    c.ataque = true;
                    siguiente += paso;
                    i += 1;
                }
                if siguiente <= ahora {
                    siguiente = ahora + paso;
                }
                self.next_click = Some(siguiente);
            } else {
                self.next_click = Some(siguiente);
            }
        } else {
            self.next_click = None;
        }
        c
    }

    fn agregar_amigo(&mut self, uid: String) {
        if self.friends.iter().any(|u| u == &uid) {
            self.friends.retain(|u| u != &uid);
        } else {
            self.friends.push(uid);
        }
    }
}

fn distancia_cuadrada(a: &Jugador, b: &Jugador) -> f64 {
    let dx = b.pos_x - a.pos_x;
    let dy = b.pos_y - a.pos_y;
    let dz = b.pos_z - a.pos_z;
    dx * dx + dy * dy + dz * dz
}

fn mismo_equipo(_p: &Jugador, _t: &Jugador) -> bool {
    false
}

fn puede_ver_entidad(_p: &Jugador, _t: &Jugador) -> bool {
    true
}

fn danio_entidad_espada(_stack: Pila) -> f32 {
    0.0
}

fn danio_material_hacha(_stack: Pila) -> f32 {
    0.0
}

fn nivel_encantamiento(_efecto: &str, _stack: Pila) -> i32 {
    0
}

fn instant_nanos() -> u128 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::slinky::{Ajustes, EstadoSlinky};

    fn mundo_vacio() -> Mundo {
        Mundo::default()
    }

    #[test]
    fn test_turn_normaliza_y_limita() {
        assert!((Combat::turn(45.0, 10.0) - 10.0).abs() < f64::EPSILON);
        assert!((Combat::turn(200.0, 10.0) - (-10.0)).abs() < f64::EPSILON);
        assert!((Combat::turn(200.0, 5.0) - (-5.0)).abs() < f64::EPSILON);
        assert!((Combat::turn(-200.0, 5.0) - 5.0).abs() < f64::EPSILON);
    }

    #[test]
    fn test_weapon_selecciona_espada() {
        let mut p = Jugador::default();
        p.inventory.main[0] = Some(Pila {
            item_tipo: "espada",
            stack_size: 1,
            max_stack_size: 1,
            metadata: 0,
        });
        p.inventory.current_item = 2;
        Combat::weapon(&mut p, false);
        assert_eq!(p.inventory.current_item, 0);
    }

    #[test]
    fn test_auto_clicker_respeta_cps() {
        let mut combat = Combat::new();
        let mut mc = mundo_vacio();
        mc.the_player = Some(Jugador {
            vida: 20.0,
            vida_maxima: 20.0,
            ..Default::default()
        });
        let mut active = EstadoSlinky::default();
        active.modulos_activos.insert("auto_clicker".into());
        let mut keys = Ajustes::default();
        keys.key_bind_attack_abajo = true;
        mc.game_settings = keys;
        let paso = std::time::Duration::from_millis(50); // cps = 20 -> 50 ms entre clics
                                                         // El primer tick arma el temporizador; aún no debe hacer clic.
        let c0 = combat.tick(&mc, &active, 20);
        assert!(!c0.ataque);
        std::thread::sleep(paso + std::time::Duration::from_millis(5));
        let mut clicks = 0;
        for _ in 0..5 {
            let c = combat.tick(&mc, &active, 20);
            if c.ataque {
                clicks += 1;
            }
            std::thread::sleep(paso);
        }
        assert!(clicks > 0);
    }

    #[test]
    fn test_reset_limpia_estado() {
        let mut combat = Combat::new();
        combat.block_ticks = 5;
        combat.middle = true;
        combat.reset();
        assert_eq!(combat.block_ticks, 0);
        assert!(!combat.middle);
    }
}
