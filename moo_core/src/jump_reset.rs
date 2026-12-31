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
    /// Cancela el intento si no se puede saltar dentro de esta ventana.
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

        // hurtTime sube al recibir daño. Detectamos el flanco de 0 a >0,
        // evitando disparar repetidamente mientras el contador decrece.
        if self.previous_hurt_time == 0 && snapshot.hurt_time > 0 {
            self.pending_since_ms = Some(now_ms);
        }
        self.previous_hurt_time = snapshot.hurt_time;

        let Some(started) = self.pending_since_ms else {
            return false;
        };
        let elapsed = now_ms.saturating_sub(started);

        if elapsed > settings.max_wait_ms {
            self.pending_since_ms = None;
            return false;
        }
        if elapsed < settings.delay_ms || !snapshot.on_ground {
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
    fn waits_until_grounded_but_respects_window() {
        let mut module = JumpReset::default();
        let settings = Settings {
            delay_ms: 20,
            max_wait_ms: 100,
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
        assert!(module.tick(grounded(8), true, settings, 30));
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
