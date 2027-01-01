//! Motor de decisión de JumpReset para MooClient.
//!
//! Este módulo es independiente del runtime de Minecraft. El host debe
//! alimentar un Snapshot actualizado en cada tick y aplicar `true` como una
//! pulsación de salto de un solo tick. No lee ni modifica memoria del juego.

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Snapshot {
    /// Contador `hurtTime` del jugador local (Minecraft 1.8.9).
    pub hurt_time: u8,
    pub on_ground: bool,
    pub in_water: bool,
    pub in_lava: bool,
    pub riding: bool,
    pub flying: bool,
    pub alive: bool,
    pub focused: bool,
    pub paused: bool,
    pub screen_open: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Settings {
    /// Espera desde la detección del daño antes de permitir el salto.
    pub delay_ms: u64,
    /// Cancela una espera explícita aunque todavía haya daño pendiente.
    pub max_wait_ms: u64,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            delay_ms: 0,
            max_wait_ms: 180,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct JumpReset {
    previous_hurt_time: u8,
    pending_since_ms: Option<u64>,
    last_jump_ms: Option<u64>,
}

impl JumpReset {
    pub fn reset(&mut self) {
        *self = Self::default();
    }

    /// Evalúa un tick y devuelve `true` una sola vez cuando corresponde
    /// solicitar un salto. `now_ms` debe ser monotónico.
    pub fn tick(
        &mut self,
        snapshot: Snapshot,
        enabled: bool,
        settings: Settings,
        now_ms: u64,
    ) -> bool {
        if !enabled
            || !snapshot.alive
            || !snapshot.focused
            || snapshot.paused
            || snapshot.screen_open
            || snapshot.in_water
            || snapshot.in_lava
            || snapshot.riding
            || snapshot.flying
        {
            self.pending_since_ms = None;
            self.previous_hurt_time = snapshot.hurt_time;
            return false;
        }

        // El contador normalmente decrece. Una subida, incluso desde un valor
        // no nulo, indica un golpe nuevo. Nunca se espera a aterrizar por un
        // golpe observado en el aire: eso produciría un salto tardío.
        let new_hit = snapshot.hurt_time > self.previous_hurt_time;
        self.previous_hurt_time = snapshot.hurt_time;
        if new_hit {
            self.pending_since_ms = snapshot.on_ground.then_some(now_ms);
        }

        let Some(started) = self.pending_since_ms else {
            return false;
        };
        if !snapshot.on_ground || snapshot.hurt_time == 0 || now_ms < started {
            self.pending_since_ms = None;
            return false;
        }
        let elapsed = now_ms.saturating_sub(started);

        if elapsed > settings.max_wait_ms {
            self.pending_since_ms = None;
            return false;
        }
        if elapsed < settings.delay_ms {
            return false;
        }

        self.pending_since_ms = None;
        self.last_jump_ms = Some(now_ms);
        true
    }

    pub fn last_jump_ms(&self) -> Option<u64> {
        self.last_jump_ms
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn grounded(hurt_time: u8) -> Snapshot {
        Snapshot {
            hurt_time,
            on_ground: true,
            alive: true,
            focused: true,
            ..Snapshot::default()
        }
    }

    #[test]
    fn jumps_once_when_damage_is_detected_on_ground() {
        let mut module = JumpReset::default();
        let settings = Settings::default();

        assert!(!module.tick(grounded(0), true, settings, 10));
        assert!(module.tick(grounded(10), true, settings, 20));
        assert!(!module.tick(grounded(9), true, settings, 30));
    }

    #[test]
    fn airborne_hit_never_turns_into_a_late_landing_jump() {
        let mut module = JumpReset::default();
        let settings = Settings {
            delay_ms: 20,
            max_wait_ms: 300,
        };
        let airborne = Snapshot {
            hurt_time: 10,
            alive: true,
            focused: true,
            ..Snapshot::default()
        };

        assert!(!module.tick(grounded(0), true, settings, 0));
        assert!(!module.tick(airborne, true, settings, 10));
        assert!(!module.tick(grounded(9), true, settings, 20));
        assert!(!module.tick(grounded(8), true, settings, 250));
        assert_eq!(module.last_jump_ms(), None);
    }

    #[test]
    fn a_second_hit_refreshing_hurt_time_triggers_once_more() {
        let mut module = JumpReset::default();
        let settings = Settings::default();
        assert!(!module.tick(grounded(0), true, settings, 0));
        assert!(module.tick(grounded(10), true, settings, 50));
        assert!(!module.tick(grounded(9), true, settings, 100));
        assert!(!module.tick(grounded(4), true, settings, 150));
        assert!(module.tick(grounded(10), true, settings, 200));
        assert!(!module.tick(grounded(9), true, settings, 250));
        assert_eq!(module.last_jump_ms(), Some(200));
    }

    #[test]
    fn explicit_delay_is_cancelled_if_player_leaves_ground() {
        let mut module = JumpReset::default();
        let settings = Settings {
            delay_ms: 100,
            max_wait_ms: 180,
        };
        let mut airborne = grounded(9);
        airborne.on_ground = false;
        assert!(!module.tick(grounded(0), true, settings, 0));
        assert!(!module.tick(grounded(10), true, settings, 50));
        assert!(!module.tick(airborne, true, settings, 100));
        assert!(!module.tick(grounded(8), true, settings, 200));
        assert_eq!(module.last_jump_ms(), None);
    }

    #[test]
    fn cancels_when_disabled_or_gui_opens() {
        let mut module = JumpReset::default();
        let settings = Settings::default();

        assert!(!module.tick(grounded(0), true, settings, 0));
        assert!(!module.tick(grounded(10), false, settings, 10));
        assert!(!module.tick(grounded(9), true, settings, 20));

        assert!(!module.tick(grounded(0), true, settings, 30));
        let gui = Snapshot {
            hurt_time: 10,
            alive: true,
            focused: true,
            screen_open: true,
            ..Snapshot::default()
        };
        assert!(!module.tick(gui, true, settings, 40));
    }

    #[test]
    fn delay_is_applied() {
        let mut module = JumpReset::default();
        let settings = Settings {
            delay_ms: 40,
            max_wait_ms: 100,
        };

        assert!(!module.tick(grounded(0), true, settings, 0));
        assert!(!module.tick(grounded(10), true, settings, 10));
        assert!(!module.tick(grounded(9), true, settings, 30));
        assert!(module.tick(grounded(8), true, settings, 50));
    }
}
