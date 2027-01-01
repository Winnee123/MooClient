//! Motor de decisión de JumpReset para MooClient.
//!
//! Este módulo es independiente del runtime de Minecraft. El host debe
//! alimentar un Snapshot actualizado en cada tick y aplicar `true` como una
//! pulsación de salto de un solo tick. No lee ni modifica memoria del juego.

use std::collections::hash_map::RandomState;
use std::hash::BuildHasher;

const ONE_TICK_MS: u64 = 50;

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
    /// Probabilidad de aceptar cada golpe en el suelo.
    pub chance_pct: u8,
    /// Rango inclusivo de probabilidad de respetar el retraso sin añadir un tick.
    pub accuracy_min_pct: u8,
    pub accuracy_max_pct: u8,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            delay_ms: 0,
            max_wait_ms: 180,
            chance_pct: 100,
            accuracy_min_pct: 100,
            accuracy_max_pct: 100,
        }
    }
}

/// Extrae un entero en 0..upper. Descarta la fracción final de un rango
/// incompleto para que todos los resultados tengan el mismo peso.
fn roll_below(upper: u8) -> u8 {
    let bound = u64::from(upper);
    let limit = u64::MAX - u64::MAX % bound;
    loop {
        let value = RandomState::new().hash_one(());
        if value < limit {
            return (value % bound) as u8;
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct PendingJump {
    started_ms: u64,
    delay_ms: u64,
    max_wait_ms: u64,
}

impl Settings {
    fn plan(self, now_ms: u64, mut roll: impl FnMut(u8) -> u8) -> Option<PendingJump> {
        if self.chance_pct > 100
            || self.accuracy_max_pct > 100
            || self.accuracy_min_pct > self.accuracy_max_pct
            || roll(100) >= self.chance_pct
        {
            return None;
        }

        let accuracy =
            self.accuracy_min_pct + roll(self.accuracy_max_pct - self.accuracy_min_pct + 1);
        let delay_ms = if roll(100) < accuracy {
            self.delay_ms
        } else {
            self.delay_ms.checked_add(ONE_TICK_MS)?
        };
        (delay_ms <= self.max_wait_ms).then_some(PendingJump {
            started_ms: now_ms,
            delay_ms,
            max_wait_ms: self.max_wait_ms,
        })
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct JumpReset {
    previous_hurt_time: u8,
    pending: Option<PendingJump>,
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
        self.tick_with_roll(snapshot, enabled, settings, now_ms, roll_below)
    }

    fn tick_with_roll(
        &mut self,
        snapshot: Snapshot,
        enabled: bool,
        settings: Settings,
        now_ms: u64,
        roll: impl FnMut(u8) -> u8,
    ) -> bool {
        // Una subida del contador indica otro golpe, incluso si no llegó a
        // cero. Observarla también al cancelar evita saltar al aterrizar.
        let new_hit = snapshot.hurt_time > self.previous_hurt_time;
        self.previous_hurt_time = snapshot.hurt_time;
        if !enabled
            || !snapshot.alive
            || !snapshot.focused
            || !snapshot.on_ground
            || snapshot.hurt_time == 0
            || snapshot.paused
            || snapshot.screen_open
            || snapshot.in_water
            || snapshot.in_lava
            || snapshot.riding
            || snapshot.flying
        {
            self.pending = None;
            return false;
        }

        // El golpe fija el resultado y su ventana una sola vez. Un golpe
        // posterior reemplaza la espera anterior, incluso si sale rechazado.
        if new_hit {
            self.pending = settings.plan(now_ms, roll);
        }

        let Some(pending) = self.pending else {
            return false;
        };
        let elapsed = now_ms.saturating_sub(pending.started_ms);
        if now_ms < pending.started_ms || elapsed > pending.max_wait_ms {
            self.pending = None;
            return false;
        }
        if elapsed < pending.delay_ms {
            return false;
        }

        self.pending = None;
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
    fn chance_is_sampled_once_per_grounded_hit() {
        let mut module = JumpReset::default();
        let settings = Settings {
            chance_pct: 30,
            ..Settings::default()
        };
        let mut rolls = [30, 29, 0, 99].into_iter();
        let mut roll = |_| rolls.next().expect("unexpected reroll");
        let mut air = grounded(10);
        air.on_ground = false;
        assert!(!module.tick_with_roll(air, true, settings, 0, &mut roll));
        assert!(!module.tick_with_roll(grounded(8), true, settings, 10, &mut roll));
        assert!(!module.tick_with_roll(grounded(10), true, settings, 20, &mut roll));
        assert!(!module.tick_with_roll(grounded(10), true, settings, 30, &mut roll));
        assert!(!module.tick_with_roll(grounded(7), true, settings, 40, &mut roll));
        assert!(module.tick_with_roll(grounded(10), true, settings, 50, &mut roll));
        assert!(!module.tick_with_roll(grounded(9), true, settings, 60, &mut roll));
        assert_eq!(rolls.next(), None);
    }

    #[test]
    fn zero_chance_rejects_even_the_lowest_roll_and_replaces_an_old_plan() {
        let mut module = JumpReset::default();
        let mut settings = Settings {
            delay_ms: 40,
            ..Settings::default()
        };
        assert!(!module.tick(grounded(8), true, settings, 0));
        settings.chance_pct = 0;
        assert!(!module.tick_with_roll(grounded(10), true, settings, 10, |_| 0));
        settings.chance_pct = 100;
        assert!(!module.tick(grounded(9), true, settings, 50));
        assert_eq!(module.last_jump_ms(), None);
    }

    #[test]
    fn inclusive_accuracy_range_decides_between_delay_and_one_extra_tick() {
        let settings = Settings {
            delay_ms: 20,
            max_wait_ms: 70,
            accuracy_min_pct: 30,
            accuracy_max_pct: 60,
            ..Settings::default()
        };
        for (offset, due_ms) in [(0, 70), (30, 20)] {
            let mut module = JumpReset::default();
            let mut rolls = [(100, 99), (31, offset), (100, 30)].into_iter();
            let mut roll = |upper| {
                let (bound, value) = rolls.next().expect("unexpected reroll");
                assert_eq!(upper, bound);
                value
            };
            for now in [0, 19, 20, 69, 70, 71] {
                assert_eq!(
                    module.tick_with_roll(grounded(9), true, settings, now, &mut roll),
                    now == due_ms
                );
            }
            assert_eq!(rolls.next(), None);
            assert_eq!(module.last_jump_ms(), Some(due_ms));
        }
    }

    #[test]
    fn accuracy_miss_never_overruns_window_or_survives_interruption() {
        let settings = Settings {
            accuracy_min_pct: 0,
            accuracy_max_pct: 0,
            max_wait_ms: 50,
            ..Settings::default()
        };
        let mut module = JumpReset::default();
        let too_short = Settings {
            max_wait_ms: 49,
            ..settings
        };
        assert!(!module.tick(grounded(10), true, too_short, 0));
        assert!(!module.tick(grounded(9), true, settings, 50));

        let air = Snapshot {
            on_ground: false,
            ..grounded(9)
        };
        for (snapshot, enabled, now) in [
            (air, true, 110),
            (grounded(9), false, 110),
            (grounded(0), true, 110),
            (grounded(9), true, 99),
            (grounded(9), true, 151),
        ] {
            module.reset();
            assert!(!module.tick(grounded(10), true, settings, 100));
            assert!(!module.tick(snapshot, enabled, settings, now));
            assert_eq!(module.pending, None);
            assert!(!module.tick(grounded(snapshot.hurt_time), true, settings, now.max(150)));
            assert_eq!(module.last_jump_ms(), None);
        }
    }

    #[test]
    fn airborne_hit_never_turns_into_a_late_landing_jump() {
        let mut module = JumpReset::default();
        let settings = Settings {
            delay_ms: 20,
            max_wait_ms: 300,
            ..Settings::default()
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
            ..Settings::default()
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
            ..Settings::default()
        };

        assert!(!module.tick(grounded(0), true, settings, 0));
        assert!(!module.tick(grounded(10), true, settings, 10));
        assert!(!module.tick(grounded(9), true, settings, 30));
        assert!(module.tick(grounded(8), true, settings, 50));
    }
}
