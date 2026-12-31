//! Lógica pura de JumpReset. No lee ni modifica Minecraft por sí sola.
//! El adaptador del juego debe proporcionar un Snapshot por tick y ejecutar
//! la acción de salto cuando tick() devuelva true.

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Snapshot {
    pub hurt_time: i32,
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
    /// Tiempo mínimo desde que se detecta el daño antes de saltar.
    pub delay_ms: u64,
    /// Tiempo máximo que esperamos a que el jugador toque el suelo.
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

#[derive(Debug, Default)]
pub struct JumpReset {
    previous_hurt_time: i32,
    pending_since_ms: Option<u64>,
}

impl JumpReset {
    pub fn new() -> Self {
        Self::default()
    }

    /// Devuelve true una sola vez por evento de daño cuando corresponde saltar.
    ///
    /// `now_ms` debe ser un reloj monotónico en milisegundos, no la hora del
    /// sistema. El llamador debe invocar este método una vez por tick.
    pub fn tick(
        &mut self,
        snapshot: Snapshot,
        enabled: bool,
        settings: Settings,
        now_ms: u64,
    ) -> bool {
        let hurt_time = snapshot.hurt_time.max(0);

        let eligible = enabled
            && snapshot.alive
            && snapshot.focused
            && !snapshot.paused
            && !snapshot.screen_open
            && !snapshot.in_water
            && !snapshot.in_lava
            && !snapshot.riding
            && !snapshot.flying;

        if !eligible {
            self.pending_since_ms = None;
            self.previous_hurt_time = hurt_time;
            return false;
        }

        // Detecta el flanco de entrada al estado de daño.
        if self.previous_hurt_time <= 0 && hurt_time > 0 {
            self.pending_since_ms = Some(now_ms);
        }
        self.previous_hurt_time = hurt_time;

        let Some(started_at) = self.pending_since_ms else {
            return false;
        };

        if hurt_time <= 0 {
            self.pending_since_ms = None;
            return false;
        }

        let elapsed = now_ms.saturating_sub(started_at);
        if elapsed > settings.max_wait_ms {
            self.pending_since_ms = None;
            return false;
        }

        if elapsed < settings.delay_ms || !snapshot.on_ground {
            return false;
        }

        // Consumir el evento garantiza que no se repita mientras hurt_time > 0.
        self.pending_since_ms = None;
        true
    }

    pub fn reset(&mut self) {
        self.previous_hurt_time = 0;
        self.pending_since_ms = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn snapshot(hurt_time: i32, on_ground: bool) -> Snapshot {
        Snapshot {
            hurt_time,
            on_ground,
            alive: true,
            focused: true,
            ..Snapshot::default()
        }
    }

    #[test]
    fn salta_una_sola_vez_por_evento_de_dano() {
        let mut module = JumpReset::new();
        let settings = Settings::default();

        assert!(!module.tick(snapshot(0, true), true, settings, 0));
        assert!(module.tick(snapshot(8, true), true, settings, 1));
        assert!(!module.tick(snapshot(7, true), true, settings, 2));
        assert!(!module.tick(snapshot(0, true), true, settings, 3));
        assert!(module.tick(snapshot(5, true), true, settings, 4));
    }

    #[test]
    fn espera_hasta_que_el_jugador_toque_el_suelo() {
        let mut module = JumpReset::new();
        let settings = Settings::default();

        assert!(!module.tick(snapshot(8, false), true, settings, 10));
        assert!(module.tick(snapshot(7, true), true, settings, 20));
    }

    #[test]
    fn respeta_el_delay_configurado() {
        let mut module = JumpReset::new();
        let settings = Settings {
            delay_ms: 40,
            max_wait_ms: 180,
        };

        assert!(!module.tick(snapshot(8, true), true, settings, 100));
        assert!(!module.tick(snapshot(7, true), true, settings, 139));
        assert!(module.tick(snapshot(6, true), true, settings, 140));
    }

    #[test]
    fn cancela_si_se_desactiva_o_se_abre_una_pantalla() {
        let mut module = JumpReset::new();
        let settings = Settings::default();

        assert!(!module.tick(snapshot(8, true), true, settings, 10));
        assert!(!module.tick(snapshot(7, true), false, settings, 11));

        let mut module = JumpReset::new();
        assert!(!module.tick(snapshot(8, true), true, settings, 10));
        let mut gui = snapshot(7, true);
        gui.screen_open = true;
        assert!(!module.tick(gui, true, settings, 11));
    }

    #[test]
    fn cancela_si_no_toca_el_suelo_dentro_del_limite() {
        let mut module = JumpReset::new();
        let settings = Settings {
            delay_ms: 0,
            max_wait_ms: 20,
        };

        assert!(!module.tick(snapshot(8, false), true, settings, 100));
        assert!(!module.tick(snapshot(7, true), true, settings, 121));
        assert!(!module.tick(snapshot(6, true), true, settings, 122));
    }

    #[test]
    fn no_actua_en_agua_montura_o_si_pierde_el_foco() {
        let settings = Settings::default();

        let mutations: [fn(&mut Snapshot); 3] = [
            |s| s.in_water = true,
            |s| s.riding = true,
            |s| s.focused = false,
        ];
        for mutate in mutations {
            let mut module = JumpReset::new();
            let mut state = snapshot(8, true);
            mutate(&mut state);
            assert!(!module.tick(state, true, settings, 10));
        }
    }
}
