//! Cálculo puro de Aim Assist. El adaptador del juego decide cuándo y cómo
//! aplicar `SalidaAim`; este módulo no accede a la JVM, red ni entrada nativa.

use crate::config::{AjustesAim, Config, ModoAim};

#[derive(Clone, Copy, Debug)]
pub struct JugadorVista {
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub altura_ojos: f64,
    pub yaw: f64,
    pub pitch: f64,
}

#[derive(Clone, Copy, Debug)]
pub struct Objetivo<'a> {
    pub id: &'a str,
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub altura: f64,
    /// El adaptador debe excluir al jugador local, amigos y equipos aquí.
    pub elegible: bool,
    pub visible: bool,
}

#[derive(Clone, Copy, Debug)]
pub struct Fotograma<'a> {
    /// Tiempo monotónico en milisegundos, de la fuente del adaptador.
    pub ahora_ms: u64,
    /// Estado efectivo del módulo que entrega el adaptador del juego.
    pub habilitado: bool,
    pub jugador: JugadorVista,
    pub objetivos: &'a [Objetivo<'a>],
    pub en_foco: bool,
    pub menu_abierto: bool,
    pub atacando: bool,
    pub usando_item: bool,
    pub minando: bool,
}

/// Normal y Human dan un desplazamiento. Silent devuelve el ángulo absoluto
/// para un giro visible e inmediato. El nombre de la variante Servidor se
/// mantiene por compatibilidad con el runtime anterior.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum SalidaAim<'a> {
    Camara {
        objetivo: &'a str,
        delta_yaw: f64,
        delta_pitch: f64,
    },
    Servidor {
        objetivo: &'a str,
        yaw: f64,
        pitch: f64,
    },
}

#[derive(Clone, Copy, Debug)]
struct Candidato<'a> {
    objetivo: &'a str,
    yaw: f64,
    pitch: f64,
    delta_yaw: f64,
    delta_pitch: f64,
    error_angular: f64,
    distancia: f64,
    margen_yaw: f64,
    margen_pitch: f64,
}

fn envolver_angulo(angulo: f64) -> f64 {
    (angulo + 180.0).rem_euclid(360.0) - 180.0
}

fn vista_valida(j: JugadorVista) -> bool {
    [j.x, j.y, j.z, j.altura_ojos, j.yaw, j.pitch]
        .iter()
        .all(|v| v.is_finite())
        && j.altura_ojos >= 0.0
}

fn candidato<'a>(j: JugadorVista, t: Objetivo<'a>, ajustes: AjustesAim) -> Option<Candidato<'a>> {
    if !t.elegible || !t.visible || t.id.is_empty() || t.altura <= 0.0 {
        return None;
    }
    if ![t.x, t.y, t.z, t.altura].iter().all(|v| v.is_finite()) {
        return None;
    }
    let dx = t.x - j.x;
    let dz = t.z - j.z;
    let dy = t.y + t.altura * 0.7 - j.y - j.altura_ojos;
    let horizontal = dx.hypot(dz);
    let distancia = horizontal.hypot(dy);
    // Cuando los cuerpos se superponen, un desplazamiento mínimo puede
    // invertir el ángulo horizontal. No hay una dirección estable que seguir.
    if horizontal < 0.30 || distancia > ajustes.alcance_decimas as f64 / 10.0 {
        return None;
    }
    let yaw = envolver_angulo(dz.atan2(dx).to_degrees() - 90.0);
    let pitch = (-dy.atan2(horizontal).to_degrees()).clamp(-90.0, 90.0);
    let delta_yaw = envolver_angulo(yaw - j.yaw);
    let delta_pitch = pitch - j.pitch;
    let error_angular = delta_yaw.hypot(delta_pitch);
    // FOV es la desviación angular máxima respecto a la mira, no el diámetro.
    if error_angular > ajustes.fov_grados as f64 {
        return None;
    }
    Some(Candidato {
        objetivo: t.id,
        yaw,
        pitch,
        delta_yaw,
        delta_pitch,
        error_angular,
        distancia,
        margen_yaw: 0.09_f64.atan2(horizontal).to_degrees().min(9.0),
        margen_pitch: (t.altura * 0.10).atan2(horizontal).to_degrees().min(12.0),
    })
}

fn elegir<'a>(
    j: JugadorVista,
    objetivos: &'a [Objetivo<'a>],
    ajustes: AjustesAim,
    anterior: Option<&str>,
) -> Option<Candidato<'a>> {
    let mejor = objetivos
        .iter()
        .filter_map(|&t| candidato(j, t, ajustes))
        .min_by(|a, b| {
            a.error_angular
                .total_cmp(&b.error_angular)
                .then_with(|| a.distancia.total_cmp(&b.distancia))
                .then_with(|| a.objetivo.cmp(b.objetivo))
        })?;
    let Some(anterior) = anterior else {
        return Some(mejor);
    };
    let actual = objetivos
        .iter()
        .filter_map(|&t| candidato(j, t, ajustes))
        .find(|c| c.objetivo == anterior);
    match actual {
        // Evita alternar entre jugadores cercanos a la mira. Un nuevo objetivo
        // debe mejorar el error de forma apreciable para romper el seguimiento.
        Some(actual)
            if mejor.objetivo != anterior
                && mejor.error_angular + 0.5 >= actual.error_angular * 0.7 =>
        {
            Some(actual)
        }
        _ => Some(mejor),
    }
}

fn semilla_objetivo(id: &str) -> u64 {
    let mut h = 0xcbf2_9ce4_8422_2325u64;
    for b in id.bytes() {
        h ^= b as u64;
        h = h.wrapping_mul(0x0000_0100_0000_01b3);
    }
    h.max(1)
}

/// Una vez centrado el eje, las pequeñas variaciones de posición no deben
/// volver a moverlo. Los márgenes equivalen a distancias sobre el cuerpo.
#[derive(Debug, Default)]
struct Eje {
    siguiendo: bool,
    anterior: f64,
    esperado: Option<f64>,
    manual_hasta: u64,
}

impl Eje {
    fn corregir(&mut self, paso: PasoCamara, eje: MedidaEje) -> f64 {
        let MedidaEje {
            angulo,
            error,
            filtrado,
            margen,
            velocidad,
        } = eje;
        if let Some(esperado) = self.esperado {
            let raton = envolver_angulo(angulo - esperado);
            if raton.abs() > 0.15 && raton * error < 0.0 {
                self.manual_hasta = paso.ahora_ms.saturating_add(85);
            }
        }
        if error.abs() <= 0.14 || (error * self.anterior < 0.0 && error.abs() <= margen) {
            self.siguiendo = false;
        } else if error.abs() > margen {
            self.siguiendo = true;
        }
        self.anterior = error;
        // Nunca corregir contra el movimiento manual o hacia un punto que
        // ya quedó al otro lado de la mira al cambiar de dirección.
        let delta =
            if !self.siguiendo || paso.ahora_ms < self.manual_hasta || filtrado * error <= 0.0 {
                0.0
            } else {
                let recorrido = error.abs().min(filtrado.abs()) * paso.respuesta;
                error.signum() * recorrido.min(velocidad * paso.fraccion_tick)
            };
        self.esperado = Some(angulo + delta);
        delta
    }
}

#[derive(Clone, Copy)]
struct PasoCamara {
    ahora_ms: u64,
    fraccion_tick: f64,
    respuesta: f64,
}

struct MedidaEje {
    angulo: f64,
    error: f64,
    filtrado: f64,
    margen: f64,
    velocidad: f64,
}

/// Guarda la reacción y el seguimiento por eje del objetivo actual.
#[derive(Debug, Default)]
pub struct AimAssist {
    modo: Option<ModoAim>,
    objetivo: Option<String>,
    adquirido_ms: u64,
    ultimo_ms: Option<u64>,
    semilla: u64,
    deriva_yaw: f64,
    deriva_pitch: f64,
    direccion_filtrada: Option<(f64, f64)>,
    horizontal: Eje,
    vertical: Eje,
}

impl AimAssist {
    pub fn reiniciar(&mut self) {
        *self = Self::default();
    }

    fn aleatorio(&mut self) -> f64 {
        // Xorshift64*: reproducible por objetivo y sin asignaciones por tick.
        self.semilla ^= self.semilla >> 12;
        self.semilla ^= self.semilla << 25;
        self.semilla ^= self.semilla >> 27;
        let bits = self.semilla.wrapping_mul(0x2545_f491_4f6c_dd1d);
        (bits as f64 / u64::MAX as f64) * 2.0 - 1.0
    }

    fn actualizar_deriva(&mut self, ahora_ms: u64) {
        let anterior = self.ultimo_ms.replace(ahora_ms).unwrap_or(ahora_ms);
        let dt = ahora_ms.saturating_sub(anterior).min(50) as f64;
        if dt <= 0.0 {
            return;
        }
        // El filtro conserva correlación entre fotogramas y acota la deriva.
        let mezcla = (dt / 300.0).clamp(0.0, 0.12);
        self.deriva_yaw =
            (self.deriva_yaw * (1.0 - mezcla) + self.aleatorio() * mezcla).clamp(-1.0, 1.0);
        self.deriva_pitch =
            (self.deriva_pitch * (1.0 - mezcla) + self.aleatorio() * mezcla).clamp(-1.0, 1.0);
    }

    pub fn avanzar<'a>(&mut self, cfg: &Config, frame: Fotograma<'a>) -> Option<SalidaAim<'a>> {
        if !frame.habilitado
            || !frame.en_foco
            || frame.menu_abierto
            || !frame.atacando
            || frame.usando_item
            || frame.minando
            || !vista_valida(frame.jugador)
            || self.ultimo_ms.is_some_and(|t| frame.ahora_ms < t)
        {
            self.reiniciar();
            return None;
        }
        let modo = cfg.aim_modo;
        if self.modo.is_some_and(|anterior| anterior != modo) {
            self.reiniciar();
        }
        self.modo = Some(modo);
        let mut ajustes = *cfg.ajustes_aim(modo);
        ajustes.limitar();
        let Some(c) = elegir(
            frame.jugador,
            frame.objetivos,
            ajustes,
            self.objetivo.as_deref(),
        ) else {
            self.reiniciar();
            return None;
        };
        let nuevo = self.objetivo.as_deref() != Some(c.objetivo);
        let dt = self
            .ultimo_ms
            .map_or(8, |t| frame.ahora_ms.saturating_sub(t).min(32));
        if nuevo {
            self.objetivo = Some(c.objetivo.to_owned());
            self.adquirido_ms = frame.ahora_ms;
            self.ultimo_ms = Some(frame.ahora_ms);
            self.semilla = (semilla_objetivo(c.objetivo) ^ frame.ahora_ms).max(1);
            self.deriva_yaw = 0.0;
            self.deriva_pitch = 0.0;
            self.direccion_filtrada = Some((c.yaw, c.pitch));
            self.horizontal = Eje::default();
            self.vertical = Eje::default();
        }
        match modo {
            ModoAim::Silent => {
                self.ultimo_ms = Some(frame.ahora_ms);
                Some(SalidaAim::Servidor {
                    objetivo: c.objetivo,
                    yaw: c.yaw,
                    pitch: c.pitch,
                })
            }
            ModoAim::Normal | ModoAim::Human => {
                let humano = modo == ModoAim::Human;
                let dt = if nuevo { dt.min(8) } else { dt } as f64;
                let mezcla = 1.0 - (-dt / if humano { 68.0 } else { 32.0 }).exp();
                let (yaw_anterior, pitch_anterior) =
                    self.direccion_filtrada.unwrap_or((c.yaw, c.pitch));
                let yaw_filtrado =
                    envolver_angulo(yaw_anterior + envolver_angulo(c.yaw - yaw_anterior) * mezcla);
                let pitch_filtrado = pitch_anterior + (c.pitch - pitch_anterior) * mezcla;
                self.direccion_filtrada = Some((yaw_filtrado, pitch_filtrado));
                if humano
                    && frame.ahora_ms.saturating_sub(self.adquirido_ms) < ajustes.reaccion_ms as u64
                {
                    self.ultimo_ms = Some(frame.ahora_ms);
                    return None;
                }
                if humano {
                    self.actualizar_deriva(frame.ahora_ms);
                } else {
                    self.ultimo_ms = Some(frame.ahora_ms);
                }
                let variacion = if humano {
                    ajustes.variacion_pct as f64 / 100.0
                } else {
                    0.0
                };
                // Los sliders expresan grados por 50 ms. El primer paso y los
                // fotogramas atrasados nunca cobran una corrección acumulada.
                let paso = PasoCamara {
                    ahora_ms: frame.ahora_ms,
                    fraccion_tick: dt / 50.0,
                    respuesta: 1.0 - (-dt / if humano { 120.0 } else { 78.0 }).exp(),
                };
                let delta_yaw = self.horizontal.corregir(
                    paso,
                    MedidaEje {
                        angulo: frame.jugador.yaw,
                        error: c.delta_yaw,
                        filtrado: envolver_angulo(yaw_filtrado - frame.jugador.yaw),
                        margen: c.margen_yaw,
                        velocidad: ajustes.yaw_decimas as f64 / 10.0
                            * (1.0 + self.deriva_yaw * variacion),
                    },
                );
                let delta_pitch = self.vertical.corregir(
                    paso,
                    MedidaEje {
                        angulo: frame.jugador.pitch,
                        error: c.delta_pitch,
                        filtrado: pitch_filtrado - frame.jugador.pitch,
                        margen: c.margen_pitch,
                        velocidad: ajustes.pitch_decimas as f64 / 10.0
                            * (1.0 + self.deriva_pitch * variacion),
                    },
                );
                Some(SalidaAim::Camara {
                    objetivo: c.objetivo,
                    delta_yaw,
                    delta_pitch,
                })
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn config_activa() -> Config {
        Config::default()
    }

    fn jugador() -> JugadorVista {
        JugadorVista {
            x: 0.0,
            y: 0.0,
            z: 0.0,
            altura_ojos: 1.62,
            yaw: 0.0,
            pitch: 0.0,
        }
    }

    fn objetivo<'a>(id: &'a str, x: f64, z: f64) -> Objetivo<'a> {
        Objetivo {
            id,
            x,
            y: 0.0,
            z,
            altura: 1.8,
            elegible: true,
            visible: true,
        }
    }

    fn frame<'a>(t: u64, objetivos: &'a [Objetivo<'a>]) -> Fotograma<'a> {
        Fotograma {
            ahora_ms: t,
            habilitado: true,
            jugador: jugador(),
            objetivos,
            en_foco: true,
            menu_abierto: false,
            atacando: true,
            usando_item: false,
            minando: false,
        }
    }

    #[test]
    fn elige_el_visible_mas_cerca_del_centro_y_respeta_cono_y_alcance() {
        let cfg = config_activa();
        let targets = [objetivo("lado", 1.0, 3.0), objetivo("centro", 0.0, 3.0)];
        let mut motor = AimAssist::default();
        let salida = motor.avanzar(&cfg, frame(0, &targets)).unwrap();
        assert!(matches!(
            salida,
            SalidaAim::Camara {
                objetivo: "centro",
                ..
            }
        ));
        let mut fuera = objetivo("lejos", 0.0, 7.0);
        assert!(motor.avanzar(&cfg, frame(50, &[fuera])).is_none());
        fuera.z = 3.0;
        fuera.visible = false;
        assert!(motor.avanzar(&cfg, frame(100, &[fuera])).is_none());
        fuera.visible = true;
        fuera.elegible = false;
        assert!(motor.avanzar(&cfg, frame(150, &[fuera])).is_none());
        assert!(motor
            .avanzar(&cfg, frame(200, &[objetivo("fuera_fov", 3.0, 0.0)]))
            .is_none());
    }

    #[test]
    fn normal_limita_cada_eje_y_silent_devuelve_el_angulo_completo() {
        let mut cfg = config_activa();
        cfg.aim_normal.fov_grados = 90;
        cfg.aim_normal.alcance_decimas = 60;
        let mut target = objetivo("diagonal", 3.0, 3.0);
        target.y = 2.0;
        let mut motor = AimAssist::default();
        match motor.avanzar(&cfg, frame(0, &[target])).unwrap() {
            SalidaAim::Camara {
                delta_yaw,
                delta_pitch,
                ..
            } => {
                assert!(delta_yaw.abs() <= 3.0 && delta_yaw.abs() > 0.0);
                assert!(delta_pitch.abs() <= 2.0 && delta_pitch.abs() > 0.0);
            }
            _ => panic!("Normal debe devolver ajuste de cámara"),
        }
        cfg.aim_modo = ModoAim::Silent;
        cfg.aim_silent.fov_grados = 90;
        cfg.aim_silent.alcance_decimas = 60;
        assert!(matches!(
            motor.avanzar(&cfg, frame(50, &[target])),
            Some(SalidaAim::Servidor {
                objetivo: "diagonal",
                ..
            })
        ));
    }

    #[test]
    fn human_espera_reaccion_y_reinicia_al_perder_foco_o_objetivo() {
        let mut cfg = config_activa();
        cfg.aim_modo = ModoAim::Human;
        cfg.aim_human.reaccion_ms = 100;
        cfg.aim_human.fov_grados = 90;
        let target = [objetivo("a", 1.0, 3.0)];
        let mut motor = AimAssist::default();
        assert!(motor.avanzar(&cfg, frame(0, &target)).is_none());
        assert!(motor.avanzar(&cfg, frame(99, &target)).is_none());
        assert!(motor.avanzar(&cfg, frame(100, &target)).is_some());
        let mut sin_foco = frame(101, &target);
        sin_foco.en_foco = false;
        assert!(motor.avanzar(&cfg, sin_foco).is_none());
        assert!(motor.avanzar(&cfg, frame(200, &target)).is_none());
        assert!(motor.avanzar(&cfg, frame(300, &target)).is_some());
        let nuevo = [objetivo("b", 1.0, 3.0)];
        assert!(motor.avanzar(&cfg, frame(301, &nuevo)).is_none());
    }

    #[test]
    fn human_acota_y_suaviza_la_variacion_y_rechaza_nan() {
        let mut cfg = config_activa();
        cfg.aim_modo = ModoAim::Human;
        cfg.aim_human.reaccion_ms = 0;
        cfg.aim_human.fov_grados = 90;
        cfg.aim_human.variacion_pct = 50;
        let target = [objetivo("a", 2.0, 3.0)];
        let mut motor = AimAssist::default();
        let mut anterior = 0.0;
        for i in 0..20 {
            let salida = motor.avanzar(&cfg, frame(i * 50, &target)).unwrap();
            let SalidaAim::Camara {
                delta_yaw,
                delta_pitch,
                ..
            } = salida
            else {
                panic!("Human debe devolver ajuste de cámara")
            };
            assert!(delta_yaw.is_finite() && delta_pitch.is_finite());
            assert!(delta_yaw.abs() <= 3.75 && delta_pitch.abs() <= 2.7);
            assert!((motor.deriva_yaw - anterior).abs() <= 0.29);
            anterior = motor.deriva_yaw;
        }
        let mut invalido = target[0];
        invalido.x = f64::NAN;
        assert!(motor.avanzar(&cfg, frame(1000, &[invalido])).is_none());
        assert!(motor.objetivo.is_none());
    }

    #[test]
    fn desactivar_o_cambiar_modo_reinicia_la_reaccion() {
        let mut cfg = config_activa();
        cfg.aim_modo = ModoAim::Human;
        cfg.aim_human.reaccion_ms = 100;
        let targets = [objetivo("a", 1.0, 3.0)];
        let mut motor = AimAssist::default();
        assert!(motor.avanzar(&cfg, frame(0, &targets)).is_none());
        assert!(motor.avanzar(&cfg, frame(100, &targets)).is_some());
        let mut desactivado = frame(101, &targets);
        desactivado.habilitado = false;
        assert!(motor.avanzar(&cfg, desactivado).is_none());
        assert!(motor.objetivo.is_none());
        assert!(motor.avanzar(&cfg, frame(200, &targets)).is_none());
        cfg.aim_modo = ModoAim::Normal;
        assert!(motor.avanzar(&cfg, frame(250, &targets)).is_some());
        cfg.aim_modo = ModoAim::Human;
        assert!(motor.avanzar(&cfg, frame(300, &targets)).is_none());
        assert!(motor.avanzar(&cfg, frame(400, &targets)).is_some());
    }
}
