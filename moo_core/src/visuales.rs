//! Each control uses the same bounds for layout, input, loading and rendering.
use crate::{config::PALETA, grafico::Caja};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Copy)]
pub enum Control {
    Barra(u32, u32, &'static str),
    Switch,
    Opciones(&'static [&'static str]),
    Color,
    Texto(&'static str, &'static str),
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

const AUTO: Opcion = opcion("auto_scale", "auto scale", Switch, 0);
const FONT: Opcion = opcion("size", "text size", Barra(11, 20, " px"), 14);
const RADIUS: Opcion = opcion("radius", "marker spacing", Barra(25, 200, "%"), 100);
const DISPLAY: Opcion = opcion("display", "use display name", Switch, 0);
const BACKGROUND: Opcion = opcion("background", "background", Switch, 1);
const SHADOW: Opcion = opcion("shadow", "text shadow", Switch, 0);

pub const ESQUEMAS: &[(&str, &[Opcion])] = &[
    (
        "sprint",
        &[opcion("min_food", "minimum food", Barra(7, 20, " / 20"), 7)],
    ),
    (
        "no_jump_delay",
        &[opcion("delay", "jump cooldown", Barra(0, 9, " ticks"), 0)],
    ),
    (
        "inv_walk",
        &[
            opcion("forward_back", "forward and back", Switch, 1),
            opcion("strafe", "left and right", Switch, 1),
        ],
    ),
    (
        "null_move",
        &[
            opcion("forward_back", "prioritize W / S", Switch, 1),
            opcion("strafe", "prioritize A / D", Switch, 1),
        ],
    ),
    (
        "safe_walk",
        &[
            opcion("forward", "forward", Switch, 1),
            opcion("backward", "backward", Switch, 1),
            opcion("strafe", "sideways", Switch, 1),
        ],
    ),
    (
        "bridge_assist",
        &[opcion("diagonal", "include diagonals", Switch, 1)],
    ),
    (
        "auto_tool",
        &[
            opcion(
                "min_durability",
                "minimum durability",
                Barra(2, 100, " uses"),
                2,
            ),
            opcion("restore", "restore slot on release", Switch, 1),
        ],
    ),
    (
        "auto_weapon",
        &[
            opcion(
                "min_durability",
                "minimum durability",
                Barra(2, 100, " uses"),
                2,
            ),
            opcion("restore", "restore slot on release", Switch, 1),
        ],
    ),
    (
        "refill",
        &[opcion(
            "threshold",
            "refill at or below",
            Barra(1, 100, "%"),
            100,
        )],
    ),
    (
        "inv_manager",
        &[opcion("rows", "inventory rows", Barra(1, 3, " rows"), 3)],
    ),
    (
        "chest_stealer",
        &[opcion(
            "delay_ms",
            "transfer interval",
            Barra(250, 1500, " ms"),
            250,
        )],
    ),
    (
        "auto_soup",
        &[opcion("selected_only", "selected slot only", Switch, 0)],
    ),
    (
        "auto_pot",
        &[opcion(
            "health",
            "use at or below",
            Barra(1, 50, "% HP"),
            50,
        )],
    ),
    (
        "teams",
        &[opcion("require_team", "require both teams", Switch, 0)],
    ),
    (
        "anti_bot",
        &[opcion(
            "min_ticks",
            "minimum age",
            Barra(20, 200, " ticks"),
            20,
        )],
    ),
    (
        "friends",
        &[
            opcion("lock", "lock friend list", Switch, 0),
            opcion("notify", "show friend changes", Switch, 1),
        ],
    ),
    (
        "weapons",
        &[
            opcion("sword", "allow swords", Switch, 1),
            opcion("axe", "allow axes", Switch, 1),
        ],
    ),
    (
        "timer",
        &[opcion("percent", "client clock", Barra(25, 200, "%"), 100)],
    ),
    (
        "fast_mine",
        &[opcion("ticks", "block delay", Barra(1, 5, " ticks"), 1)],
    ),
    (
        "fast_place",
        &[opcion("ticks", "placement delay", Barra(1, 4, " ticks"), 1)],
    ),
    (
        "no_hit_delay",
        &[opcion("ticks", "miss delay", Barra(0, 10, " ticks"), 0)],
    ),
    (
        "no_use_delay",
        &[opcion("ticks", "use delay", Barra(0, 4, " ticks"), 0)],
    ),
    ("debug", &[opcion("frames", "visuals status", Switch, 1)]),
    (
        "player_esp",
        &[
            opcion(
                "style",
                "marker style",
                Opciones(&["box", "edges", "wire", "round", "stick"]),
                0,
            ),
            opcion("box", "bounding box", Switch, 1),
            opcion("normal", "true size", Switch, 1),
            GROSOR,
            COLOR,
            opcion("fill", "fill density", Barra(0, 100, "%"), 0),
            opcion("health", "health bar", Switch, 0),
            opcion("name", "name", Switch, 0),
            DISPLAY,
            opcion("background", "name background", Switch, 1),
            RANGO,
            opcion("hide_bots", "hide with Anti Bot", Switch, 0),
            opcion("enemy", "exclude teammates and friends", Switch, 0),
            opcion("priority", "friends or listed players only", Switch, 0),
            opcion("listed", "listed players only", Switch, 0),
            opcion("names", "player list", Texto("", "Alex, Steve"), 0),
        ],
    ),
    (
        "name_tags",
        &[
            AUTO,
            FONT,
            BACKGROUND,
            opcion("opacity", "background density", Barra(0, 100, "%"), 100),
            opcion("color", "text color", Color, 7),
            DISPLAY,
            opcion("players", "players", Switch, 1),
            opcion("hide_bots", "hide with Anti Bot", Switch, 0),
            opcion("health", "player health", Switch, 0),
            opcion("distance", "player distance", Switch, 1),
            opcion("effects", "player effects", Switch, 0),
            opcion("equipment", "equipment", Switch, 0),
            opcion("strength", "strength effect", Switch, 0),
            opcion("range", "player range", Barra(4, 64, " blocks"), 64),
            opcion("animals", "animals", Switch, 0),
            opcion("animal_health", "animal health", Switch, 0),
            opcion("animal_distance", "animal distance", Switch, 1),
            opcion("animal_effects", "animal effects", Switch, 0),
            opcion("animal_range", "animal range", Barra(4, 64, " blocks"), 64),
            opcion("mobs", "mobs", Switch, 0),
            opcion("mob_health", "mob health", Switch, 0),
            opcion("mob_distance", "mob distance", Switch, 1),
            opcion("mob_effects", "mob effects", Switch, 0),
            opcion("mob_range", "mob range", Barra(4, 64, " blocks"), 64),
        ],
    ),
    (
        "gui",
        &[
            opcion("keystrokes", "show keystrokes", Switch, 1),
            opcion("key_style", "key style", Opciones(&["WASD", "arrows"]), 0),
            opcion(
                "mouse_style",
                "mouse style",
                Opciones(&["text", "icons"]),
                0,
            ),
            opcion("space", "show spacebar", Switch, 1),
            opcion("cps_only", "mouse CPS only", Switch, 0),
            opcion("color", "text color", Color, 7),
            opcion("pressed_color", "pressed color", Color, 4),
        ],
    ),
    (
        "item_esp",
        &[
            ESTILO,
            DISTANCIA,
            opcion("group", "group nearby items", Switch, 0),
            AUTO,
            FONT,
            opcion("whitelist", "allowed items only", Switch, 0),
            opcion(
                "allowed",
                "names or item IDs",
                Texto("", "Apple, 260, 264"),
                0,
            ),
            GROSOR,
            RANGO,
            opcion("color", "color", Color, 2),
        ],
    ),
    (
        "block_esp",
        &[
            ESTILO,
            DISTANCIA,
            GROSOR,
            opcion("color", "outline color", Color, 0),
            opcion("fill", "fill density", Barra(0, 100, "%"), 0),
            opcion("fill_color", "overlay color", Color, 0),
            opcion("range", "range", Barra(1, 6, " blocks"), 6),
            opcion("tracer", "tracer", Switch, 0),
        ],
    ),
    (
        "chest_esp",
        &[
            ESTILO,
            DISTANCIA,
            GROSOR,
            opcion("range", "range", Barra(4, 32, " blocks"), 32),
            opcion("open", "highlight open lids", Switch, 0),
            opcion("chest", "chests", Switch, 1),
            opcion("color", "chest color", Color, 5),
            opcion("trapped", "trapped chests", Switch, 0),
            opcion("trapped_color", "trapped color", Color, 6),
            opcion("ender", "ender chests", Switch, 0),
            opcion("ender_color", "ender color", Color, 1),
            opcion("hopper", "hoppers", Switch, 0),
            opcion("hopper_color", "hopper color", Color, 3),
            opcion("furnace", "furnaces", Switch, 0),
            opcion("furnace_color", "furnace color", Color, 5),
            opcion("dispenser", "dispensers", Switch, 0),
            opcion("dispenser_color", "dispenser color", Color, 2),
            opcion("dropper", "droppers", Switch, 0),
            opcion("dropper_color", "dropper color", Color, 4),
        ],
    ),
    (
        "pointers",
        &[
            opcion("style", "shape", Opciones(&["dot", "arrow"]), 1),
            TAM,
            RADIUS,
            opcion("distance", "distance", Switch, 0),
            opcion("fade", "fade with distance", Switch, 0),
            RANGO,
            COLOR,
        ],
    ),
    (
        "indicators",
        &[
            opcion(
                "mode",
                "alert type",
                Opciones(&["always", "threat", "hit only"]),
                1,
            ),
            opcion("label", "warning label", Switch, 1),
            opcion("distance", "distance", Switch, 0),
            TAM,
            RADIUS,
            RANGO,
            opcion("color", "color", Color, 6),
            opcion("uncommon_color", "rare projectiles", Color, 5),
            opcion("arrow", "arrows", Switch, 1),
            opcion("pearl", "pearls", Switch, 1),
            opcion("potion", "potions", Switch, 1),
            opcion("egg", "eggs", Switch, 1),
            opcion("snowball", "snowballs", Switch, 1),
            opcion("fireball", "fireballs", Switch, 1),
        ],
    ),
    (
        "trajectories",
        &[
            opcion("style", "path", Opciones(&["dots", "line"]), 0),
            opcion("ghost", "preview bow charge", Switch, 0),
            opcion("size", "size", Barra(1, 6, " px"), 3),
            opcion("color", "path color", Color, 2),
            opcion("aim_color", "start color", Color, 7),
            opcion("target_color", "impact color", Color, 6),
        ],
    ),
    (
        "ping_fix",
        &[
            opcion(
                "position",
                "position",
                Opciones(&["right", "center", "left"]),
                0,
            ),
            BACKGROUND,
            COLOR,
            FONT,
        ],
    ),
    (
        "fullbright",
        &[
            opcion("brightness", "brightness", Barra(100, 1000, "%"), 1000),
            opcion("fade_ms", "fade time", Barra(0, 2000, " ms"), 0),
        ],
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
            opcion("order", "order", Opciones(&["default", "A-Z", "length"]), 0),
            opcion("hud", "HUD entries", Switch, 1),
            opcion("watermark", "HUD watermark", Switch, 1),
            opcion("limit", "max rows", Barra(1, 40, ""), 40),
            opcion(
                "color_mode",
                "color mode",
                Opciones(&["custom", "GUI", "module"]),
                0,
            ),
            COLOR,
            BACKGROUND,
            SHADOW,
            opcion("smooth", "smooth font", Switch, 1),
            opcion("animations", "animations", Switch, 0),
            opcion("click", "click to disable in editor", Switch, 0),
            opcion("rescale", "rescale", Switch, 0),
            opcion("scale", "scale", Barra(50, 200, "%"), 100),
            opcion("suffix", "suffix", Opciones(&["none", "basic", "full"]), 0),
            opcion("hide", "hide listed modules", Switch, 0),
            opcion(
                "hidden",
                "hidden modules",
                Texto("", "name tags, item esp"),
                0,
            ),
            opcion("custom", "add custom text", Switch, 0),
            opcion("text", "custom text", Texto("MooClient", "MooClient"), 0),
            opcion("set_custom_color", "use custom text color", Switch, 1),
            opcion("custom_color", "custom text color", Color, 7),
        ],
    ),
    (
        "notifications",
        &[
            opcion("duration", "duration", Barra(1, 8, " s"), 3),
            FONT,
            BACKGROUND,
            SHADOW,
            opcion("color", "text color", Color, 7),
            opcion("accent", "border color", Color, 0),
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
    // Both pages edit the underlying HUD switch, including old profiles.
    pub fn valor(self, id: &str, cfg: &crate::config::Config) -> u32 {
        if self.clave == "watermark" {
            cfg.watermark as u32
        } else if self.clave == "keystrokes" {
            cfg.keystrokes as u32
        } else {
            cfg.visuales.get(id, self.clave)
        }
    }
    pub fn limites(self) -> (u32, u32) {
        match self.tipo {
            Barra(lo, hi, _) => (lo, hi),
            Switch => (0, 1),
            Opciones(labels) => (0, labels.len() as u32 - 1),
            Color => (0, PALETA.len() as u32 - 1),
            Texto(..) => (0, 0),
        }
    }
    pub fn zona(self, fila: Caja) -> Caja {
        let y = (fila.t + fila.b) / 2;
        match self.tipo {
            Barra(..) => Caja::nueva(fila.l + 6, y, fila.r - 6, y + 22),
            Switch => Caja::nueva(fila.r - 42, y - 15, fila.r, y + 15),
            Texto(..) => Caja::nueva(fila.l, fila.t + 21, fila.r, fila.b - 3),
            Color | Opciones(_) if self.apilada(fila) => {
                Caja::nueva(fila.l, fila.t + 20, fila.r, fila.b - 2)
            }
            Color | Opciones(_) => {
                let ancho = match self.tipo {
                    Color => 226,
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
    pub fn apilada(self, fila: Caja) -> bool {
        match self.tipo {
            Texto(..) => true,
            Color => fila.ancho() < 345 || self.nombre.len() > 14,
            Opciones(labels) => labels.len() > 3 || fila.ancho() < 305,
            _ => false,
        }
    }
    fn cantidad(self) -> u32 {
        self.limites().1 + 1 + u32::from(matches!(self.tipo, Color))
    }
    pub fn segmento(self, fila: Caja, i: u32) -> Caja {
        let zona = self.zona(fila);
        let count = self.cantidad() as i32;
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
            ((dx + 1) * self.cantidad() - 1)
                .div_euclid(w)
                .min(self.cantidad() - 1)
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Ajustes {
    pub fijados: BTreeSet<&'static str>,
    pub sin_lista: BTreeSet<&'static str>,
    pub sin_aviso: BTreeSet<&'static str>,
    // Only overrides are stored. This keeps old profiles at the shipped defaults.
    valores: BTreeMap<(&'static str, &'static str), u32>,
    textos: BTreeMap<(&'static str, &'static str), String>,
}

// Distinguish an explicit RGB value (including black) from palette indexes.
pub const RGB_EXACTO: u32 = 1 << 24;

impl Ajustes {
    pub fn restablecer(&mut self, id: &str) {
        self.valores.retain(|(m, _), _| *m != id);
        self.textos.retain(|(m, _), _| *m != id);
        self.sin_lista.remove(id);
        self.sin_aviso.remove(id);
    }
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
        self.color_for(id, "color", acento)
    }
    pub fn color_for(&self, id: &str, clave: &str, acento: u32) -> u32 {
        let elegido = self.get(id, clave);
        if elegido >= RGB_EXACTO {
            (elegido & 0xffffff).swap_bytes() >> 8
        } else if elegido == 0 {
            acento
        } else {
            PALETA[elegido as usize].0.colorref()
        }
    }
    fn inicial_texto(id: &str, clave: &str) -> Option<&'static str> {
        opciones(id).iter().find_map(|op| match op.tipo {
            Texto(inicial, _) if op.clave == clave => Some(inicial),
            _ => None,
        })
    }
    pub fn texto<'a>(&'a self, id: &'a str, clave: &'a str) -> &'a str {
        self.textos
            .get(&(id, clave))
            .map(String::as_str)
            .unwrap_or_else(|| Self::inicial_texto(id, clave).unwrap_or(""))
    }
    pub fn set_texto(&mut self, id: &'static str, clave: &'static str, valor: &str) -> bool {
        let Some(inicial) = Self::inicial_texto(id, clave) else {
            return false;
        };
        let limpio: String = valor
            .chars()
            .filter(|&c| caracter_valido(c))
            .take(192)
            .collect();
        if limpio == self.texto(id, clave) {
            return false;
        }
        if limpio == inicial {
            self.textos.remove(&(id, clave));
        } else {
            self.textos.insert((id, clave), limpio);
        }
        true
    }
    pub fn set(&mut self, id: &'static str, op: Opcion, valor: u32) -> bool {
        let (lo, hi) = op.limites();
        let nuevo = if matches!(op.tipo, Color) && (RGB_EXACTO..2 * RGB_EXACTO).contains(&valor) {
            valor
        } else {
            valor.clamp(lo, hi)
        };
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
    pub fn cargar(&mut self, texto: &str, leer: impl Fn(&str) -> Option<i32>) {
        let json =
            serde_json::from_str::<serde_json::Value>(texto.trim_start_matches('\u{feff}')).ok();
        for (clave, conjunto) in [
            ("ui_pinned", &mut self.fijados),
            ("ui_unlisted", &mut self.sin_lista),
            ("ui_muted", &mut self.sin_aviso),
        ] {
            if let Some(ids) = json
                .as_ref()
                .and_then(|j| j.get(clave))
                .and_then(|j| j.as_array())
            {
                for id in ids.iter().filter_map(|v| v.as_str()) {
                    if let Some(i) = crate::modules::indice_por_id(id) {
                        conjunto.insert(crate::modules::MODULOS[i].id);
                    }
                }
            }
        }
        for &(id, ops) in ESQUEMAS {
            for &op in ops {
                let key = format!("visual_{id}_{}", op.clave);
                if matches!(op.clave, "watermark" | "keystrokes") {
                    continue;
                }
                if matches!(op.tipo, Texto(..)) {
                    if let Some(v) = json
                        .as_ref()
                        .and_then(|j| j.get(&key))
                        .and_then(|v| v.as_str())
                    {
                        self.set_texto(id, op.clave, v);
                    }
                } else if let Some(v) = leer(&key) {
                    self.set(id, op, v.max(0) as u32);
                }
            }
        }
    }
    pub fn escribir(&self, salida: &mut String) {
        for (clave, ids) in [
            ("ui_pinned", &self.fijados),
            ("ui_unlisted", &self.sin_lista),
            ("ui_muted", &self.sin_aviso),
        ] {
            if !ids.is_empty() {
                salida.push_str(&format!("  \"{clave}\": {},\n", serde_json::json!(ids)));
            }
        }
        for &(id, ops) in ESQUEMAS {
            for op in ops {
                let key = op.clave;
                if matches!(key, "watermark" | "keystrokes") {
                    continue;
                }
                if matches!(op.tipo, Texto(..)) {
                    let cadena = serde_json::Value::from(self.texto(id, key));
                    salida.push_str(&format!("  \"visual_{id}_{key}\": {cadena},\n"));
                    continue;
                }
                let value = self.get(id, key);
                salida.push_str(&format!("  \"visual_{id}_{key}\": {value},\n"));
            }
        }
    }
}

pub fn caracter_valido(c: char) -> bool {
    !c.is_control() && !matches!(c, '"' | '\\' | '{' | '}')
}

/// A draft belongs to one visible field. It never modifies a profile on Escape.
pub struct Edicion {
    id: &'static str,
    op: Opcion,
    pub fila: usize,
    pub valor: String,
    pub cursor: usize,
    pub seleccionado: bool,
}

impl Edicion {
    pub fn nueva(
        id: &'static str,
        fila: usize,
        op: Opcion,
        ajustes: &Ajustes,
        acento: u32,
    ) -> Self {
        let color = matches!(op.tipo, Color);
        let valor = if color {
            format!(
                "{:06X}",
                ajustes.color_for(id, op.clave, acento).swap_bytes() >> 8
            )
        } else {
            ajustes.texto(id, op.clave).to_owned()
        };
        Self {
            id,
            fila,
            op,
            cursor: valor.len(),
            valor,
            seleccionado: color,
        }
    }
    pub fn confirmar(self, ajustes: &mut Ajustes) -> bool {
        if matches!(self.op.tipo, Color) {
            if self.valor.len() != 6 {
                return false;
            }
            u32::from_str_radix(&self.valor, 16)
                .is_ok_and(|rgb| ajustes.set(self.id, self.op, RGB_EXACTO | rgb))
        } else {
            ajustes.set_texto(self.id, self.op.clave, self.valor.trim())
        }
    }
    pub fn completo(&self) -> bool {
        !matches!(self.op.tipo, Color) || self.valor.len() == 6
    }
    fn anterior(&self) -> usize {
        self.valor[..self.cursor]
            .char_indices()
            .next_back()
            .map_or(0, |(i, _)| i)
    }
    fn siguiente(&self) -> usize {
        self.cursor
            + self.valor[self.cursor..]
                .chars()
                .next()
                .map_or(0, char::len_utf8)
    }
    pub fn mover(&mut self, tecla: u16) -> bool {
        use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
            VK_DELETE, VK_END, VK_HOME, VK_LEFT, VK_RIGHT,
        };
        match tecla {
            VK_LEFT => {
                self.cursor = if self.seleccionado {
                    0
                } else {
                    self.anterior()
                }
            }
            VK_RIGHT => {
                self.cursor = if self.seleccionado {
                    self.valor.len()
                } else {
                    self.siguiente()
                }
            }
            VK_HOME => self.cursor = 0,
            VK_END => self.cursor = self.valor.len(),
            VK_DELETE if self.seleccionado => {
                self.valor.clear();
                self.cursor = 0;
            }
            VK_DELETE => {
                let fin = self.siguiente();
                self.valor.drain(self.cursor..fin);
            }
            _ => return false,
        }
        self.seleccionado = false;
        true
    }
    pub fn escribir(&mut self, c: char) {
        if c == '\u{1}' {
            self.seleccionado = true;
            return;
        }
        let hex = matches!(self.op.tipo, Color);
        let borrar = c == '\u{8}';
        if !borrar && (!caracter_valido(c) || (hex && !c.is_ascii_hexdigit())) {
            return;
        }
        if self.seleccionado {
            self.valor.clear();
            self.cursor = 0;
            self.seleccionado = false;
            if borrar {
                return;
            }
        }
        if borrar {
            let inicio = self.anterior();
            self.valor.drain(inicio..self.cursor);
            self.cursor = inicio;
        } else if self.valor.chars().count() < if hex { 6 } else { 192 } {
            self.valor
                .insert(self.cursor, if hex { c.to_ascii_uppercase() } else { c });
            self.cursor += c.len_utf8();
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
                Some("camera") => Some("camera unavailable · try first person"),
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
    fn las_25_preferencias_del_agente_coinciden_con_el_menu_y_el_json() {
        // Read the declarations actually shipped in the Java agent, including
        // the two bounds. A second table of expected numbers can drift too.
        let source = include_str!("../../moo_agent/src/moo/agent/ModuleOptions.java");
        let mut agent = BTreeMap::new();
        for call in source.split("read(source, result,").skip(1) {
            let (args, _) = call.split_once(");").expect("ModuleOptions.read");
            let mut args = args.split(',').map(str::trim);
            let key = args.next().unwrap().trim_matches('"');
            let limits: Vec<u32> = args.map(|s| s.parse().unwrap()).collect();
            assert_eq!(limits.len(), 3, "{key}");
            assert!(agent.insert(key, limits).is_none(), "duplicate {key}");
        }
        assert_eq!(agent.len(), 25);
        let defaults: serde_json::Value =
            serde_json::from_str(&Config::default().a_json()).unwrap();
        for id in [
            "sprint",
            "no_jump_delay",
            "inv_walk",
            "null_move",
            "safe_walk",
            "bridge_assist",
            "auto_tool",
            "auto_weapon",
            "refill",
            "inv_manager",
            "chest_stealer",
            "auto_soup",
            "auto_pot",
            "teams",
            "anti_bot",
            "friends",
            "weapons",
        ] {
            assert!(!opciones(id).is_empty(), "{id}");
            for &op in opciones(id) {
                let key = format!("{id}_{}", op.clave);
                let java = agent
                    .remove(key.as_str())
                    .unwrap_or_else(|| panic!("{key}"));
                let (lo, hi) = op.limites();
                assert_eq!(java, [lo, hi, op.inicial], "{key}");
                assert_eq!(matches!(op.tipo, Switch), (lo, hi) == (0, 1), "{key}");
                let saved = format!("visual_{key}");
                assert_eq!(
                    defaults[&saved].as_u64(),
                    Some(u64::from(op.inicial)),
                    "{key}"
                );
            }
        }
        assert!(agent.is_empty(), "missing controls for {agent:?}");
    }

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
    fn editar_listas_unicode_y_colores_no_modifica_otros_ajustes() {
        use windows_sys::Win32::UI::Input::KeyboardAndMouse::{VK_DELETE, VK_HOME, VK_LEFT};
        let mut cfg = Config::default();
        let op = opciones("item_esp")
            .iter()
            .find(|op| op.clave == "allowed")
            .unwrap();
        let mut input = Edicion::nueva("item_esp", 0, *op, &cfg.visuales, 0);
        for c in "xÁrbol, 260.".chars() {
            input.escribir(c);
        }
        input.mover(VK_LEFT);
        input.mover(VK_DELETE);
        input.mover(VK_HOME);
        input.mover(VK_DELETE);
        assert!(input.confirmar(&mut cfg.visuales));
        let json = format!("\u{feff}{}", cfg.a_json());
        assert_eq!(
            Config::parsear(&json).visuales.texto("item_esp", "allowed"),
            "Árbol, 260"
        );
        let mut hex = Edicion::nueva("player_esp", 0, COLOR, &cfg.visuales, 0x2674ab);
        assert_eq!(hex.valor, "AB7426");
        for c in "Z#F90".chars() {
            hex.escribir(c);
        }
        assert!(!hex.completo());
        assert!(!hex.confirmar(&mut cfg.visuales));
        assert_eq!(cfg.visuales.get("player_esp", "color"), 0);
        let mut hex = Edicion::nueva("player_esp", 0, COLOR, &cfg.visuales, 0x2674ab);
        for c in "000000".chars() {
            hex.escribir(c);
        }
        assert!(hex.confirmar(&mut cfg.visuales));
        assert_eq!(
            Config::parsear(&cfg.a_json())
                .visuales
                .color("player_esp", 0x123456),
            0
        );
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
            let mut keys = std::collections::BTreeSet::new();
            for &op in ops {
                assert!(keys.insert(op.clave), "duplicate {id} {}", op.clave);
                if matches!(op.clave, "watermark" | "keystrokes") {
                    continue;
                }
                if matches!(op.tipo, Texto(..)) {
                    cfg.visuales.set_texto(id, op.clave, "foo, bar");
                    continue;
                }
                if let Opciones(labels) = op.tipo {
                    assert!(matches!(labels.len(), 2 | 3 | 5));
                }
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
