//! Temporización y emisión de clics del Auto Clicker local.
//!
//! El estado se actualiza desde el ciclo existente del HUD. No crea hilos ni
//! espera activamente: cada tick puede producir, como máximo, un clic.

use crate::config::{
    ActivacionAutoClicker, Config, CpsAutoClicker, PatronClic, CPS_MAXIMO, CPS_MINIMO,
};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    SendInput, INPUT, INPUT_0, INPUT_MOUSE, MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP, MOUSEINPUT,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TipoClic {
    /// Con el botón físico abajo, soltar y volver a pulsar genera un clic.
    Manteniendo,
    /// En modo Toggle, una pulsación completa no deja el botón retenido.
    Pulso,
}

/// La lógica de activación y del reloj es independiente de Win32.
pub struct AutoClicker {
    proximo: Option<Instant>,
    inicio_actividad: Option<Instant>,
    tecla_anterior: bool,
    tecla_armada: bool,
    semilla: u64,
}

impl Default for AutoClicker {
    fn default() -> Self {
        let semilla = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(1, |d| d.as_nanos() as u64);
        Self::con_semilla(semilla)
    }
}

impl AutoClicker {
    fn con_semilla(semilla: u64) -> Self {
        Self {
            proximo: None,
            inicio_actividad: None,
            tecla_anterior: false,
            tecla_armada: false,
            semilla: semilla.max(1),
        }
    }

    pub fn detener(&mut self) {
        self.proximo = None;
        self.inicio_actividad = None;
    }

    pub fn siguiente_tick(&self) -> Option<Instant> {
        self.proximo
    }

    pub fn suspender(&mut self) {
        self.detener();
        self.tecla_armada = false;
    }

    /// Detecta el flanco de la tecla. También observa su estado sin foco para
    /// impedir un Toggle accidental al volver al juego con la tecla pulsada.
    pub fn tecla_pulsada(&mut self, abajo: bool, juego_listo: bool) -> bool {
        if !juego_listo {
            self.tecla_anterior = abajo;
            self.tecla_armada = false;
            return false;
        }
        if !self.tecla_armada {
            self.tecla_anterior = abajo;
            self.tecla_armada = !abajo;
            return false;
        }
        let pulsada = juego_listo && abajo && !self.tecla_anterior;
        self.tecla_anterior = abajo;
        pulsada
    }

    fn siguiente_aleatorio(&mut self) -> u64 {
        // Xorshift64*: suficiente para variar intervalos, sin dependencia ni
        // estado compartido con el hilo de interfaz.
        self.semilla ^= self.semilla >> 12;
        self.semilla ^= self.semilla << 25;
        self.semilla ^= self.semilla >> 27;
        self.semilla.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }

    fn intervalo(&mut self, cfg: &Config, ahora: Instant) -> Duration {
        let cps = match cfg.auto_clicker_cps_modo {
            CpsAutoClicker::Fixed => cfg.auto_clicker_cps.clamp(CPS_MINIMO, CPS_MAXIMO),
            CpsAutoClicker::Range => {
                let a = cfg.auto_clicker_min_cps.clamp(CPS_MINIMO, CPS_MAXIMO);
                let b = cfg.auto_clicker_max_cps.clamp(CPS_MINIMO, CPS_MAXIMO);
                let min = a.min(b);
                let max = a.max(b);
                min + self.siguiente_aleatorio() as u32 % (max - min + 1)
            }
        };
        let jitter = if cfg.auto_clicker_patron == PatronClic::Jitter {
            (self.siguiente_aleatorio() % 161) as i64 - 80
        } else {
            0
        };
        let randomize = if cfg.auto_clicker_randomize {
            (self.siguiente_aleatorio() % 241) as i64 - 120
        } else {
            0
        };
        // Tras 8 s de actividad continua la pausa crece poco a poco hasta
        // un 20 %. Al soltar o suspender el módulo se reinicia el contador.
        let agotamiento = if cfg.auto_clicker_simular_agotamiento {
            self.inicio_actividad.map_or(0, |inicio| {
                let ms = ahora.saturating_duration_since(inicio).as_millis();
                (ms.saturating_sub(8_000).min(20_000) as i64) / 100
            })
        } else {
            0
        };
        let factor = (1_000 + jitter + randomize + agotamiento).clamp(800, 1_400) as u64;
        let intervalo = (1_000_000_000 / cps as u64) * factor / 1_000;
        Duration::from_nanos(intervalo.max(1_000_000_000 / CPS_MAXIMO as u64))
    }

    /// Calcula un solo evento por tick. Un retraso descarta clics vencidos:
    /// nunca intenta "recuperarlos" en ráfaga. La variación respeta el
    /// máximo global de 25 CPS.
    pub fn avanzar(
        &mut self,
        ahora: Instant,
        cfg: &Config,
        juego_listo: bool,
        boton_izquierdo: bool,
    ) -> Option<TipoClic> {
        let tipo = match cfg.auto_clicker_activacion {
            ActivacionAutoClicker::Hold if boton_izquierdo => TipoClic::Manteniendo,
            ActivacionAutoClicker::Toggle if !boton_izquierdo => TipoClic::Pulso,
            _ => {
                self.detener();
                return None;
            }
        };
        if !cfg.auto_clicker_activo() || !juego_listo {
            self.detener();
            return None;
        }
        match self.proximo {
            None => {
                self.inicio_actividad = Some(ahora);
                self.proximo = Some(ahora + self.intervalo(cfg, ahora));
                None
            }
            Some(proximo) if ahora < proximo => None,
            Some(_) => {
                self.proximo = Some(ahora + self.intervalo(cfg, ahora));
                Some(tipo)
            }
        }
    }
}

/// Envía el par de eventos de ratón al proceso que ya tiene el foco. El
/// llamador comprueba foco, cursor y estado físico inmediatamente antes.
pub fn emitir_clic(tipo: TipoClic) -> bool {
    let flags = match tipo {
        TipoClic::Manteniendo => [MOUSEEVENTF_LEFTUP, MOUSEEVENTF_LEFTDOWN],
        TipoClic::Pulso => [MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP],
    };
    let evento = |flags| INPUT {
        r#type: INPUT_MOUSE,
        Anonymous: INPUT_0 {
            mi: MOUSEINPUT {
                dwFlags: flags,
                ..Default::default()
            },
        },
    };
    let eventos = flags.map(evento);
    unsafe {
        let enviados = SendInput(2, eventos.as_ptr(), std::mem::size_of::<INPUT>() as i32);
        if enviados == 1 {
            // Si Windows sólo aceptó el primer evento, restaura el estado
            // previo para no dejar un botón sintético retenido o soltado.
            let restaurar = evento(flags[1]);
            SendInput(1, &restaurar, std::mem::size_of::<INPUT>() as i32);
        }
        enviados == 2
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::modules::indice_por_id;

    fn config_activa() -> Config {
        let mut cfg = Config::default();
        cfg.alternar_modulo(indice_por_id("auto_clicker").unwrap());
        cfg
    }

    #[test]
    fn hold_requiere_boton_y_respeta_intervalo() {
        let cfg = config_activa();
        let mut auto = AutoClicker::con_semilla(1);
        let t = Instant::now();
        assert_eq!(auto.avanzar(t, &cfg, true, false), None);
        assert_eq!(auto.avanzar(t, &cfg, true, true), None);
        let paso = Duration::from_nanos(1_000_000_000 / cfg.auto_clicker_cps as u64);
        assert_eq!(
            auto.avanzar(t + paso, &cfg, true, true),
            Some(TipoClic::Manteniendo)
        );
        assert_eq!(
            auto.avanzar(t + paso + Duration::from_millis(1), &cfg, true, true),
            None
        );
        assert_eq!(auto.avanzar(t + paso * 2, &cfg, false, true), None);
        assert_eq!(auto.avanzar(t + paso * 3, &cfg, true, true), None);
    }

    #[test]
    fn toggle_espera_intervalo_y_no_duplica_clic_fisico() {
        let mut cfg = config_activa();
        cfg.auto_clicker_activacion = ActivacionAutoClicker::Toggle;
        let mut auto = AutoClicker::con_semilla(2);
        let t = Instant::now();
        assert_eq!(auto.avanzar(t, &cfg, true, false), None);
        let paso = Duration::from_nanos(1_000_000_000 / cfg.auto_clicker_cps as u64);
        assert_eq!(
            auto.avanzar(t + paso, &cfg, true, false),
            Some(TipoClic::Pulso)
        );
        assert_eq!(auto.avanzar(t + paso * 2, &cfg, true, true), None);
        assert_eq!(auto.avanzar(t + paso * 3, &cfg, true, false), None);
    }

    #[test]
    fn tecla_solo_cambia_en_flanco_con_foco() {
        let mut auto = AutoClicker::con_semilla(3);
        assert!(!auto.tecla_pulsada(true, false));
        assert!(!auto.tecla_pulsada(true, true));
        assert!(!auto.tecla_pulsada(false, true));
        assert!(auto.tecla_pulsada(true, true));
        assert!(!auto.tecla_pulsada(true, true));
    }

    #[test]
    fn rango_varia_entre_limites_y_descarta_retrasos() {
        let mut cfg = config_activa();
        cfg.auto_clicker_cps_modo = CpsAutoClicker::Range;
        cfg.auto_clicker_min_cps = 8;
        cfg.auto_clicker_max_cps = 13;
        let mut auto = AutoClicker::con_semilla(4);
        for _ in 0..100 {
            let paso = auto.intervalo(&cfg, Instant::now());
            assert!(paso >= Duration::from_nanos(1_000_000_000 / 13));
            assert!(paso <= Duration::from_nanos(1_000_000_000 / 8));
        }
        let t = Instant::now();
        assert_eq!(auto.avanzar(t, &cfg, true, true), None);
        assert_eq!(
            auto.avanzar(t + Duration::from_secs(2), &cfg, true, true),
            Some(TipoClic::Manteniendo)
        );
        assert_eq!(
            auto.avanzar(
                t + Duration::from_secs(2) + Duration::from_millis(1),
                &cfg,
                true,
                true
            ),
            None
        );
    }

    #[test]
    fn jitter_y_randomize_varian_solo_cuando_se_activan() {
        let mut cfg = config_activa();
        let t = Instant::now();
        let base = Duration::from_nanos(1_000_000_000 / cfg.auto_clicker_cps as u64);
        let mut auto = AutoClicker::con_semilla(11);
        for _ in 0..16 {
            assert_eq!(auto.intervalo(&cfg, t), base);
        }
        cfg.auto_clicker_patron = PatronClic::Jitter;
        let jitter: Vec<_> = (0..32).map(|_| auto.intervalo(&cfg, t)).collect();
        assert!(jitter.iter().any(|&paso| paso != base));
        assert!(jitter.iter().all(|&paso| {
            paso >= Duration::from_nanos(base.as_nanos() as u64 * 92 / 100)
                && paso <= Duration::from_nanos(base.as_nanos() as u64 * 108 / 100)
        }));
        cfg.auto_clicker_patron = PatronClic::Regular;
        cfg.auto_clicker_randomize = true;
        let aleatorios: Vec<_> = (0..32).map(|_| auto.intervalo(&cfg, t)).collect();
        assert!(aleatorios.iter().any(|&paso| paso != base));
        assert!(aleatorios.iter().all(|&paso| {
            paso >= Duration::from_nanos(base.as_nanos() as u64 * 88 / 100)
                && paso <= Duration::from_nanos(base.as_nanos() as u64 * 112 / 100)
        }));
    }

    #[test]
    fn agotamiento_reduce_cadencia_y_se_reinicia_al_soltar() {
        let mut cfg = config_activa();
        cfg.auto_clicker_simular_agotamiento = true;
        let mut auto = AutoClicker::con_semilla(12);
        let t = Instant::now();
        assert_eq!(auto.avanzar(t, &cfg, true, true), None);
        let base = auto.intervalo(&cfg, t);
        assert_eq!(auto.intervalo(&cfg, t + Duration::from_secs(8)), base);
        assert_eq!(
            auto.intervalo(&cfg, t + Duration::from_secs(28)),
            Duration::from_nanos(base.as_nanos() as u64 * 1_200 / 1_000)
        );
        assert_eq!(
            auto.avanzar(t + Duration::from_secs(29), &cfg, true, false),
            None
        );
        assert!(auto.inicio_actividad.is_none());
        assert_eq!(
            auto.avanzar(t + Duration::from_secs(30), &cfg, true, true),
            None
        );
        assert_eq!(auto.intervalo(&cfg, t + Duration::from_secs(30)), base);
    }

    #[test]
    fn variacion_nunca_excede_el_maximo_global_de_cps() {
        let mut cfg = config_activa();
        cfg.auto_clicker_cps = CPS_MAXIMO;
        cfg.auto_clicker_patron = PatronClic::Jitter;
        cfg.auto_clicker_randomize = true;
        let mut auto = AutoClicker::con_semilla(13);
        let t = Instant::now();
        for _ in 0..256 {
            assert!(auto.intervalo(&cfg, t) >= Duration::from_millis(40));
        }
    }
}
