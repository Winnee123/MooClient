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

/// El reloj espera a que el HUD confirme el envío antes de programar otro.
#[derive(Clone, Copy)]
enum Reloj {
    Parado,
    Esperando { tipo: TipoClic, proximo: Instant },
    Enviando { tipo: TipoClic, intervalo: Duration },
}

/// La lógica de activación y del reloj es independiente de Win32.
pub struct AutoClicker {
    reloj: Reloj,
    inicio_actividad: Option<Instant>,
    esperar_suelta: bool,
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
            reloj: Reloj::Parado,
            inicio_actividad: None,
            esperar_suelta: false,
            tecla_anterior: false,
            tecla_armada: false,
            semilla: semilla.max(1),
        }
    }

    pub fn detener(&mut self) {
        self.reloj = Reloj::Parado;
        self.inicio_actividad = None;
    }

    pub fn siguiente_tick(&self) -> Option<Instant> {
        match self.reloj {
            Reloj::Esperando { proximo, .. } => Some(proximo),
            _ => None,
        }
    }

    /// Un tick puede tardar en consultar el estado o en enviar la entrada.
    /// El intervalo completo empieza al terminar el envío, sin deuda pendiente.
    pub fn confirmar_envio(&mut self, enviado: bool, fin: Instant) {
        if let Reloj::Enviando { tipo, intervalo } = self.reloj {
            if enviado {
                self.reloj = Reloj::Esperando {
                    tipo,
                    proximo: fin + intervalo,
                };
            } else {
                self.detener();
            }
        }
    }

    pub fn suspender(&mut self) {
        self.detener();
        self.esperar_suelta = true;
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
        if !juego_listo {
            self.suspender();
            return None;
        }
        // No reutilizar un botón que ya estaba pulsado en otra ventana
        // o que se usó para cerrar el menú.
        if self.esperar_suelta {
            if boton_izquierdo {
                return None;
            }
            self.esperar_suelta = false;
        }
        if !cfg.auto_clicker_activo() {
            self.detener();
            return None;
        }
        let tipo = match cfg.auto_clicker_activacion {
            ActivacionAutoClicker::Hold if boton_izquierdo => TipoClic::Manteniendo,
            ActivacionAutoClicker::Toggle if !boton_izquierdo => TipoClic::Pulso,
            _ => {
                self.detener();
                return None;
            }
        };
        match self.reloj {
            Reloj::Enviando { .. } => None,
            Reloj::Esperando {
                tipo: anterior,
                proximo,
            } if anterior == tipo => {
                if ahora < proximo {
                    return None;
                }
                self.reloj = Reloj::Enviando {
                    tipo,
                    intervalo: self.intervalo(cfg, ahora),
                };
                Some(tipo)
            }
            // Al cambiar de modo, el plazo anterior queda invalidado.
            _ => {
                self.inicio_actividad = Some(ahora);
                self.reloj = Reloj::Esperando {
                    tipo,
                    proximo: ahora + self.intervalo(cfg, ahora),
                };
                None
            }
        }
    }
}

/// Envía el par de eventos de ratón al proceso que ya tiene el foco. El
/// llamador comprueba foco y estado del botón inmediatamente antes.
pub fn emitir_clic(tipo: TipoClic) -> bool {
    emitir_con(tipo, |eventos| unsafe {
        SendInput(
            eventos.len() as u32,
            eventos.as_ptr(),
            std::mem::size_of::<INPUT>() as i32,
        )
    })
}

fn emitir_con(tipo: TipoClic, mut enviar: impl FnMut(&[INPUT]) -> u32) -> bool {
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
    let enviados = enviar(&eventos);
    if enviados == 1 && tipo == TipoClic::Pulso {
        // Completar únicamente la liberación del pulso sintético. En Hold
        // Windows ya soltó el botón y repetir LEFTDOWN podría dejarlo pulsado.
        enviar(&eventos[1..]);
    }
    enviados == 2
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
        auto.confirmar_envio(true, t + paso);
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
        auto.confirmar_envio(true, t + paso);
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
        auto.confirmar_envio(true, t + Duration::from_secs(2));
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
    fn un_envio_lento_no_acumula_clics_ni_adelanta_el_siguiente() {
        let cfg = config_activa();
        let mut auto = AutoClicker::con_semilla(5);
        let t = Instant::now();
        assert_eq!(auto.avanzar(t, &cfg, true, true), None);
        let paso = auto.siguiente_tick().unwrap() - t;
        let tarde = t + Duration::from_secs(3);
        assert_eq!(
            auto.avanzar(tarde, &cfg, true, true),
            Some(TipoClic::Manteniendo)
        );
        assert_eq!(auto.siguiente_tick(), None);
        let fin = tarde + paso * 3;
        assert_eq!(auto.avanzar(fin, &cfg, true, true), None);
        auto.confirmar_envio(true, fin);
        auto.confirmar_envio(true, fin + paso);
        assert_eq!(auto.siguiente_tick(), Some(fin + paso));
        assert_eq!(
            auto.avanzar(fin + paso - Duration::from_nanos(1), &cfg, true, true),
            None
        );
        assert_eq!(
            auto.avanzar(fin + paso, &cfg, true, true),
            Some(TipoClic::Manteniendo)
        );
    }

    #[test]
    fn desactivar_cancela_tanto_el_plazo_como_una_confirmacion_tardia() {
        for en_envio in [false, true] {
            let mut cfg = config_activa();
            let mut auto = AutoClicker::con_semilla(6);
            let t = Instant::now();
            auto.avanzar(t, &cfg, true, true);
            let vence = auto.siguiente_tick().unwrap();
            if en_envio {
                assert_eq!(
                    auto.avanzar(vence, &cfg, true, true),
                    Some(TipoClic::Manteniendo)
                );
            }
            let indice = indice_por_id("auto_clicker").unwrap();
            cfg.alternar_modulo(indice);
            assert_eq!(auto.avanzar(vence, &cfg, true, true), None);
            auto.confirmar_envio(true, vence);
            assert_eq!(auto.siguiente_tick(), None);
            cfg.alternar_modulo(indice);
            assert_eq!(auto.avanzar(vence, &cfg, true, true), None);
            assert_eq!(auto.siguiente_tick(), Some(vence + (vence - t)));
        }
    }

    #[test]
    fn un_boton_pulsado_fuera_del_juego_no_reanuda_hold() {
        let cfg = config_activa();
        let mut auto = AutoClicker::con_semilla(7);
        let t = Instant::now();
        auto.avanzar(t, &cfg, true, true);
        let vence = auto.siguiente_tick().unwrap();
        assert_eq!(auto.avanzar(vence, &cfg, false, true), None);
        let vuelta = vence + Duration::from_secs(1);
        assert_eq!(auto.avanzar(vuelta, &cfg, true, true), None);
        assert_eq!(auto.siguiente_tick(), None);
        assert_eq!(auto.avanzar(vuelta, &cfg, true, false), None);
        assert_eq!(auto.avanzar(vuelta, &cfg, true, true), None);
        assert_eq!(auto.siguiente_tick(), Some(vuelta + (vence - t)));
    }

    #[test]
    fn cambiar_de_modo_o_fallar_el_envio_cancela_el_plazo_anterior() {
        let mut cfg = config_activa();
        let mut auto = AutoClicker::con_semilla(8);
        let t = Instant::now();
        auto.avanzar(t, &cfg, true, true);
        let vence = auto.siguiente_tick().unwrap();
        cfg.auto_clicker_activacion = ActivacionAutoClicker::Toggle;
        assert_eq!(auto.avanzar(vence, &cfg, true, false), None);
        let segundo = auto.siguiente_tick().unwrap();
        assert_eq!(segundo, vence + (vence - t));
        assert_eq!(
            auto.avanzar(segundo, &cfg, true, false),
            Some(TipoClic::Pulso)
        );
        auto.confirmar_envio(false, segundo);
        assert_eq!(auto.siguiente_tick(), None);
        assert_eq!(auto.avanzar(segundo, &cfg, true, false), None);
    }

    #[test]
    fn un_envio_parcial_solo_puede_reintentar_una_liberacion() {
        for tipo in [TipoClic::Manteniendo, TipoClic::Pulso] {
            for aceptados in 0..=2 {
                let mut intentos = 0;
                let completo = emitir_con(tipo, |eventos| {
                    intentos += 1;
                    if intentos == 1 {
                        assert_eq!(eventos.len(), 2);
                        aceptados
                    } else {
                        assert_eq!(eventos.len(), 1);
                        assert_eq!(eventos[0].r#type, INPUT_MOUSE);
                        // emitir_con construye todos los eventos con la variante mi.
                        assert_eq!(
                            unsafe { eventos[0].Anonymous.mi.dwFlags },
                            MOUSEEVENTF_LEFTUP
                        );
                        1
                    }
                });
                assert_eq!(completo, aceptados == 2);
                let liberar = tipo == TipoClic::Pulso && aceptados == 1;
                assert_eq!(intentos, if liberar { 2 } else { 1 });
            }
        }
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
