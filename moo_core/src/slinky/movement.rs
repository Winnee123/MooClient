//! Puerto de `Movement.java`: velocidad, aceleración rápida, parada instantánea,
//! strafe y no slow (solo mundo individual sin LAN).

use crate::slinky::{EstadoSlinky, Jugador, Mundo, Pantalla};

/// Movimiento horizontal exclusivo del mundo individual sin publicar en LAN.
pub struct Movement {
    owner_uid: Option<String>,
    last_tick: i32,
    last_hurt: i32,
    moving: bool,
}

impl Default for Movement {
    fn default() -> Self {
        Self::new()
    }
}

impl Movement {
    pub fn new() -> Self {
        Self {
            owner_uid: None,
            last_tick: 0,
            last_hurt: 0,
            moving: false,
        }
    }

    /// Indica si Minecraft está en un mundo individual sin abrir a LAN.
    pub fn local(mc: &Mundo) -> bool {
        mc.the_world.is_some() && mc.the_player.is_some() && mc.is_singleplayer
    }

    pub fn tick(&mut self, mc: &Mundo, active: &EstadoSlinky) -> Option<(f64, f64)> {
        if !Self::local(mc)
            || !mc.in_game_has_focus
            || mc.current_screen != Pantalla::Ninguna
            || mc.is_game_paused
            || !mc.display_activo
        {
            self.owner_uid = None;
            return None;
        }
        let p = match &mc.the_player {
            Some(p) => p,
            None => return None,
        };
        if self.owner_uid.as_deref() == Some(&p.uid) && self.last_tick == p.ticks_existidos {
            return None;
        }
        let consecutivo =
            self.owner_uid.as_deref() == Some(&p.uid) && self.last_tick + 1 == p.ticks_existidos;
        let liberado = consecutivo && self.moving;
        let amortiguar = Self::amortiguar(active, consecutivo, self.last_hurt, p.hurt_time);
        self.owner_uid = Some(p.uid.clone());
        self.last_tick = p.ticks_existidos;
        self.last_hurt = p.hurt_time;
        self.moving = false;

        let input = &mc.movement_input;
        if !p.is_entity_alive
            || p.espectador
            || p.is_player_sleeping
            || p.capabilities_flying
            || p.no_clip
            || p.is_riding
            || p.is_in_water
            || p.is_in_lava
            || p.is_on_ladder
            || p.is_collided_horizontally
            || p.fall_distance > 0.0
            || (!p.on_ground && p.motion_y < 0.0)
        {
            return None;
        }

        // El daño tiene prioridad.
        if p.hurt_time > 0 {
            if amortiguar {
                // p.motionX *= 0.5; p.motionZ *= 0.5;
            }
            return None;
        }
        if !p.on_ground || input.jump || input.sneak || p.is_sneaking || p.motion_y > 0.0 {
            return None;
        }
        if !active.modulos_activos.contains("instant_stop")
            && !active.modulos_activos.contains("fast_accel")
            && !active.modulos_activos.contains("strafe")
            && !active.modulos_activos.contains("no_slow")
        {
            return None;
        }

        let _piso = Self::bloque_piso(mc, p);
        let _suelo = Self::bloque_debajo(mc, p);

        self.moving = input.move_forward != 0.0 || input.move_strafe != 0.0;
        let velocidad = (p.motion_x * p.motion_x + p.motion_z * p.motion_z).sqrt();
        Self::ajustar(
            active,
            input.move_forward,
            input.move_strafe,
            p.rotation_yaw,
            0.1, // getAIMoveSpeed aproximado
            p.is_using_item,
            liberado,
            velocidad,
        )
    }

    pub fn amortiguar(active: &EstadoSlinky, consecutivo: bool, previa: i32, actual: i32) -> bool {
        consecutivo && actual > previa && active.modulos_activos.contains("velocity")
    }

    pub fn bloque_piso(_mc: &Mundo, _p: &Jugador) -> u32 {
        0
    }

    pub fn bloque_debajo(_mc: &Mundo, _p: &Jugador) -> u32 {
        0
    }

    /// Velocidad residual al final del tick. `None` conserva el movimiento original.
    pub fn ajustar(
        active: &EstadoSlinky,
        forward: f64,
        side: f64,
        yaw: f64,
        speed: f64,
        using: bool,
        was_moving: bool,
        residual: f64,
    ) -> Option<(f64, f64)> {
        if !residual.is_finite()
            || residual > 0.30
            || !yaw.is_finite()
            || !(speed > 0.0 && speed <= 0.16)
        {
            return None;
        }
        let largo = (forward * forward + side * side).sqrt();
        if !largo.is_finite() {
            return None;
        }
        if largo < 0.001 {
            return if was_moving && active.modulos_activos.contains("instant_stop") {
                Some((0.0, 0.0))
            } else {
                None
            };
        }
        let lateral = side != 0.0 && active.modulos_activos.contains("strafe");
        let restaurar = using && active.modulos_activos.contains("no_slow");
        if !lateral && !restaurar && !active.modulos_activos.contains("fast_accel") {
            return None;
        }

        let siguiente_paso = speed * f64::min(1.0, largo * 0.98);
        let paso_completo = if restaurar {
            speed * f64::min(1.0, largo * 0.98 * 5.0)
        } else {
            siguiente_paso
        };
        let crucero = paso_completo / (1.0 - 0.6 * 0.91) * if lateral { 1.12 } else { 1.0 };
        let magnitud = f64::min(
            0.28,
            f64::max(0.0, f64::min(0.34, crucero) - siguiente_paso),
        );
        let angulo = yaw.to_radians();
        let sen = angulo.sin();
        let cos = angulo.cos();
        Some((
            (side * cos - forward * sen) * magnitud / largo,
            (forward * cos + side * sen) * magnitud / largo,
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_ajustar_instant_stop() {
        let mut active = EstadoSlinky::default();
        active.modulos_activos.insert("instant_stop".into());
        let r = Movement::ajustar(&active, 0.0, 0.0, 0.0, 0.1, false, true, 0.0);
        assert_eq!(r, Some((0.0, 0.0)));
    }

    #[test]
    fn test_ajustar_sin_modulo_devuelve_none() {
        let active = EstadoSlinky::default();
        let r = Movement::ajustar(&active, 1.0, 0.0, 0.0, 0.1, false, false, 0.1);
        assert!(r.is_none());
    }

    #[test]
    fn test_amortiguar_velocity() {
        let mut active = EstadoSlinky::default();
        active.modulos_activos.insert("velocity".into());
        assert!(Movement::amortiguar(&active, true, 0, 5));
        assert!(!Movement::amortiguar(&active, false, 0, 5));
        active.modulos_activos.remove("velocity");
        assert!(!Movement::amortiguar(&active, true, 0, 5));
    }
}
