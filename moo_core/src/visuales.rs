//! Each control uses the same bounds for layout, input, loading and rendering.
use crate::{config::PALETA, grafico::Caja};
use std::collections::BTreeMap;

#[derive(Clone, Copy)]
pub enum Control {
    Barra(u32, u32, &'static str),
    Switch,
    Opciones(&'static [&'static str]),
    Color,
}

#[derive(Clone, Copy)]
pub struct Opcion {
    pub clave: &'static str,
    pub nombre: &'static str,
    pub tipo: Control,
    pub inicial: u32,
}

use Control::*;

const fn opcion(clave: &'static str, nombre: &'static str, tipo: Control, inicial: u32) -> Opcion {
    Opcion {
        clave,
        nombre,
        tipo,
        inicial,
    }
}

const COLOR: Opcion = opcion("color", "color", Color, 0);
const RANGO: Opcion = opcion("range", "range", Barra(4, 64, " blocks"), 64);
const GROSOR: Opcion = opcion("width", "line width", Barra(1, 4, " px"), 2);
const DISTANCIA: Opcion = opcion("distance", "distance", Switch, 1);
const ESTILO: Opcion = opcion("style", "display", Opciones(&["both", "label", "box"]), 0);
const TAM: Opcion = opcion("size", "size", Barra(3, 12, " px"), 6);

pub const ESQUEMAS: &[(&str, &[Opcion])] = &[
    (
        "player_esp",
        &[
            opcion("style", "outline", Opciones(&["box", "corners"]), 0),
            GROSOR,
            RANGO,
            COLOR,
        ],
    ),
    (
        "name_tags",
        &[
            DISTANCIA,
            opcion("size", "text size", Barra(11, 20, " px"), 14),
            opcion("background", "background", Switch, 1),
            RANGO,
            opcion("color", "color", Color, 7),
        ],
    ),
    (
        "item_esp",
        &[
            ESTILO,
            DISTANCIA,
            GROSOR,
            RANGO,
            opcion("color", "color", Color, 2),
        ],
    ),
    ("block_esp", &[ESTILO, DISTANCIA, GROSOR, COLOR]),
    (
        "chest_esp",
        &[
            ESTILO,
            DISTANCIA,
            GROSOR,
            opcion("range", "range", Barra(4, 32, " blocks"), 32),
            opcion("color", "color", Color, 5),
        ],
    ),
    (
        "pointers",
        &[
            opcion("style", "shape", Opciones(&["dot", "arrow"]), 1),
            TAM,
            RANGO,
            COLOR,
        ],
    ),
    (
        "indicators",
        &[
            opcion("label", "warning label", Switch, 1),
            TAM,
            RANGO,
            opcion("color", "color", Color, 6),
        ],
    ),
    (
        "trajectories",
        &[
            opcion("style", "path", Opciones(&["dots", "line"]), 0),
            opcion("size", "size", Barra(1, 6, " px"), 3),
            opcion("color", "color", Color, 2),
        ],
    ),
    (
        "ping_fix",
        &[opcion(
            "position",
            "position",
            Opciones(&["right", "center", "left"]),
            0,
        )],
    ),
    (
        "fullbright",
        &[opcion(
            "brightness",
            "brightness",
            Barra(100, 1000, "%"),
            1000,
        )],
    ),
    (
        "anti_debuff",
        &[opcion(
            "reduction",
            "nausea reduction",
            Barra(10, 100, "%"),
            100,
        )],
    ),
    (
        "mod_overlay",
        &[
            opcion("order", "order", Opciones(&["default", "A-Z"]), 0),
            opcion("hud", "HUD entries", Switch, 1),
            opcion("limit", "max rows", Barra(1, 40, ""), 40),
            COLOR,
        ],
    ),
    (
        "notifications",
        &[
            opcion("duration", "duration", Barra(1, 8, " s"), 3),
            opcion("color", "text color", Color, 7),
        ],
    ),
];

pub fn opciones(id: &str) -> &'static [Opcion] {
    ESQUEMAS
        .iter()
        .find(|(nombre, _)| *nombre == id)
        .map_or(&[], |(_, lista)| *lista)
}

impl Opcion {
    pub fn limites(self) -> (u32, u32) {
        match self.tipo {
            Barra(lo, hi, _) => (lo, hi),
            Switch => (0, 1),
            Opciones(labels) => (0, labels.len() as u32 - 1),
            Color => (0, PALETA.len() as u32 - 1),
        }
    }
    pub fn zona(self, fila: Caja) -> Caja {
        let y = (fila.t + fila.b) / 2;
        match self.tipo {
            Barra(..) => Caja::nueva(fila.l + 6, y, fila.r - 6, y + 22),
            Switch => Caja::nueva(fila.r - 42, y - 15, fila.r, y + 15),
            Color | Opciones(_) => {
                let ancho = match self.tipo {
                    Color => 224,
                    Opciones(labels) => labels.len() as i32 * 78,
                    _ => unreachable!(),
                };
                Caja::nueva(
                    fila.r - ancho.min(fila.ancho() - 64),
                    y - 16,
                    fila.r,
                    y + 16,
                )
            }
        }
    }
    pub fn segmento(self, fila: Caja, i: u32) -> Caja {
        let zona = self.zona(fila);
        let count = self.limites().1 as i32 + 1;
        let x = |i: i32| zona.l + zona.ancho() * i / count;
        Caja::nueva(x(i as i32), zona.t, x(i as i32 + 1), zona.b)
    }
    pub fn valor_x(self, fila: Caja, x: i32) -> u32 {
        let zona = self.zona(fila);
        let w = zona.ancho().max(1) as u32;
        let dx = (x - zona.l).clamp(0, w as i32) as u32;
        let (min, max) = self.limites();
        if matches!(self.tipo, Barra(..)) {
            min + ((max - min) * dx + w / 2) / w
        } else {
            ((dx + 1) * (max + 1) - 1).div_euclid(w).min(max)
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Ajustes {
    // Only overrides are stored. This keeps old profiles at the shipped defaults.
    valores: BTreeMap<(&'static str, &'static str), u32>,
}

impl Ajustes {
    pub fn get(&self, id: &str, clave: &str) -> u32 {
        self.valores.get(&(id, clave)).copied().unwrap_or_else(|| {
            opciones(id)
                .iter()
                .find(|o| o.clave == clave)
                .map_or(0, |o| o.inicial)
        })
    }
    pub fn on(&self, id: &str, clave: &str) -> bool {
        self.get(id, clave) != 0
    }
    pub fn color(&self, id: &str, acento: u32) -> u32 {
        let elegido = self.get(id, "color") as usize;
        if elegido == 0 {
            acento
        } else {
            PALETA[elegido].0.colorref()
        }
    }
    pub fn set(&mut self, id: &'static str, op: Opcion, valor: u32) -> bool {
        let (lo, hi) = op.limites();
        let nuevo = valor.clamp(lo, hi);
        if nuevo == self.get(id, op.clave) {
            return false;
        }
        if nuevo == op.inicial {
            self.valores.remove(&(id, op.clave));
        } else {
            self.valores.insert((id, op.clave), nuevo);
        }
        true
    }
    pub fn cargar(&mut self, leer: impl Fn(&str) -> Option<i32>) {
        for &(id, ops) in ESQUEMAS {
            for &op in ops {
                if let Some(v) = leer(&format!("visual_{id}_{}", op.clave)) {
                    self.set(id, op, v.max(0) as u32);
                }
            }
        }
    }
    pub fn escribir(&self, salida: &mut String) {
        for &(id, ops) in ESQUEMAS {
            for op in ops {
                let key = op.clave;
                let value = self.get(id, key);
                salida.push_str(&format!("  \"visual_{id}_{key}\": {value},\n"));
            }
        }
    }
}

// Report sustained failures once per state. A sparse scene is normal and
// must not trigger the same warning as a broken camera or disconnected game.
#[derive(Default)]
pub(crate) struct Monitor {
    ultimo: Option<&'static str>,
    desde: Option<std::time::Instant>,
    avisado: bool,
}
impl Monitor {
    pub fn comprobar(
        &mut self,
        ahora: std::time::Instant,
        permisos: u32,
        estado: Option<&str>,
    ) -> Option<&'static str> {
        let actual = if permisos & crate::visible::VISUALS == 0 {
            None
        } else {
            match estado {
                Some("ok") => None,
                Some("camera") => Some("visuals · switch to first person"),
                Some("projection") => Some("visuals · camera unavailable"),
                Some("entities") => Some("visuals · entity read failed"),
                Some("blocks") => Some("visuals · block read failed"),
                Some("path") => Some("visuals · path unavailable"),
                Some("ping") => Some("visuals · ping unavailable"),
                _ => Some("visuals · no frames from game"),
            }
        };
        if self.ultimo != actual {
            self.ultimo = actual;
            self.desde = Some(ahora);
            self.avisado = false;
        }
        if !self.avisado
            && actual.is_some()
            && self.desde.is_some_and(|t| {
                ahora.saturating_duration_since(t) >= std::time::Duration::from_millis(1500)
            })
        {
            self.avisado = true;
            return actual;
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Config;
    #[test]
    fn los_avisos_no_confunden_una_escena_vacia_con_una_desconexion() {
        use std::time::{Duration, Instant};
        let mut m = Monitor::default();
        let t = Instant::now();
        let later = |i| t + Duration::from_secs(i);
        let flag = crate::modules::extension("player_esp");
        assert_eq!(m.comprobar(t, flag, None), None);
        assert_eq!(m.comprobar(later(1), flag, Some("ok")), None);
        assert_eq!(m.comprobar(later(4), flag, Some("ok")), None);
        assert_eq!(m.comprobar(later(5), flag, Some("camera")), None);
        assert!(m
            .comprobar(later(7), flag, Some("camera"))
            .unwrap()
            .contains("first person"));
        assert_eq!(m.comprobar(later(8), flag, Some("camera")), None);
        assert_eq!(m.comprobar(later(9), flag, None), None);
        assert!(m
            .comprobar(later(11), flag, None)
            .unwrap()
            .contains("no frames"));
        assert_eq!(m.comprobar(later(12), 0, None), None);
    }

    #[test]
    fn ajustes_acotados_y_persistentes() {
        let mut cfg = Config::parsear(
            r#"{"visual_name_tags_size":90,"visual_player_esp_range":-4,"visual_auto":12}"#,
        );
        assert_eq!(cfg.visuales.get("name_tags", "size"), 20);
        assert_eq!(cfg.visuales.get("player_esp", "range"), 4);
        for &(id, ops) in ESQUEMAS {
            assert!(crate::modules::indice_por_id(id).is_some());
            for &op in ops {
                let (lo, hi) = op.limites();
                assert!((lo..=hi).contains(&op.inicial));
                let v = if op.inicial == lo { hi } else { lo };
                cfg.visuales.set(id, op, v);
                assert_eq!(cfg.visuales.get(id, op.clave), v);
            }
        }
        let json = cfg.a_json();
        assert!(serde_json::from_str::<serde_json::Value>(&json).is_ok());
        assert_eq!(Config::parsear(&json).visuales, cfg.visuales);
    }
}
