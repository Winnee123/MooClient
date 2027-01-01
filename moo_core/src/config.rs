//! Configuración persistente de MooClient (`%APPDATA%\MooClient\config.json`).

use crate::modules::MODULOS;

pub const CPS_POR_DEFECTO: u32 = 12;
pub const CPS_MINIMO: u32 = 1;
pub const CPS_MAXIMO: u32 = 25;
pub const TECLA_AUTO_CLICKER_POR_DEFECTO: u32 = 0x75; // VK_F6
pub const AIM_FOV_MIN: u32 = 5;
pub const AIM_FOV_MAX: u32 = 90;
pub const AIM_ALCANCE_MIN: u32 = 10; // decimas de bloque
pub const AIM_ALCANCE_MAX: u32 = 60;
pub const AIM_VELOCIDAD_MIN: u32 = 1; // decimas de grado por tick
pub const AIM_VELOCIDAD_MAX: u32 = 100;
pub const AIM_REACCION_MAX: u32 = 300; // milisegundos
pub const AIM_VARIACION_MAX: u32 = 50; // porcentaje
pub const JUMP_RESET_ESPERA_MAX: u32 = 2000; // milisegundos

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ActivacionAutoClicker {
    #[default]
    Hold,
    Toggle,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CpsAutoClicker {
    #[default]
    Fixed,
    Range,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PatronClic {
    #[default]
    Regular,
    Jitter,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ModoAim {
    #[default]
    Normal,
    Silent,
    Human,
}

impl ModoAim {
    pub const TODOS: [Self; 3] = [Self::Normal, Self::Silent, Self::Human];

    pub const fn clave(self) -> &'static str {
        match self {
            Self::Normal => "normal",
            Self::Silent => "silent",
            Self::Human => "human",
        }
    }
}

/// Cada modo conserva valores independientes. Las velocidades están en
/// décimas de grado por tick para mantener el JSON y los sliders enteros.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AjustesAim {
    pub fov_grados: u32,
    pub alcance_decimas: u32,
    pub yaw_decimas: u32,
    pub pitch_decimas: u32,
    pub reaccion_ms: u32,
    pub variacion_pct: u32,
}

impl AjustesAim {
    pub const NORMAL: Self = Self {
        fov_grados: 35,
        alcance_decimas: 45,
        yaw_decimas: 30,
        pitch_decimas: 20,
        reaccion_ms: 0,
        variacion_pct: 0,
    };
    pub const SILENT: Self = Self {
        fov_grados: 25,
        alcance_decimas: 40,
        yaw_decimas: 100,
        pitch_decimas: 100,
        reaccion_ms: 0,
        variacion_pct: 0,
    };
    pub const HUMAN: Self = Self {
        fov_grados: 24,
        alcance_decimas: 40,
        yaw_decimas: 25,
        pitch_decimas: 18,
        reaccion_ms: 110,
        variacion_pct: 18,
    };

    pub fn limitar(&mut self) {
        self.fov_grados = self.fov_grados.clamp(AIM_FOV_MIN, AIM_FOV_MAX);
        self.alcance_decimas = self.alcance_decimas.clamp(AIM_ALCANCE_MIN, AIM_ALCANCE_MAX);
        self.yaw_decimas = self.yaw_decimas.clamp(AIM_VELOCIDAD_MIN, AIM_VELOCIDAD_MAX);
        self.pitch_decimas = self
            .pitch_decimas
            .clamp(AIM_VELOCIDAD_MIN, AIM_VELOCIDAD_MAX);
        self.reaccion_ms = self.reaccion_ms.min(AIM_REACCION_MAX);
        self.variacion_pct = self.variacion_pct.min(AIM_VARIACION_MAX);
    }
}

/// Acepta únicamente teclas de teclado que no interfieran con el ClickGUI.
pub fn tecla_auto_clicker_valida(vk: u32) -> bool {
    (0x08..=0xfe).contains(&vk) && !matches!(vk, 0x10 | 0x1b | 0xa0 | 0xa1 | 0x01..=0x06)
}

pub fn nombre_tecla_auto_clicker(vk: u32) -> String {
    match vk {
        0x70..=0x7b => format!("f{}", vk - 0x6f),
        0x41..=0x5a | 0x30..=0x39 => (vk as u8 as char).to_ascii_lowercase().to_string(),
        0x20 => "space".into(),
        0x08 => "backspace".into(),
        0x09 => "tab".into(),
        0x11 | 0xa2 | 0xa3 => "ctrl".into(),
        0x12 | 0xa4 | 0xa5 => "alt".into(),
        0x25 => "←".into(),
        0x26 => "↑".into(),
        0x27 => "→".into(),
        0x28 => "↓".into(),
        _ => format!("vk {vk:02x}"),
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Color {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

impl Color {
    pub const fn new(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b }
    }

    /// COLORREF de GDI (0x00BBGGRR).
    pub const fn colorref(self) -> u32 {
        (self.r as u32) | ((self.g as u32) << 8) | ((self.b as u32) << 16)
    }

    /// Mezcla `self` con `otro`; `peso_otro` va de 0 (solo self) a 255 (solo otro).
    pub fn mezclar(self, otro: Color, peso_otro: u8) -> Color {
        let peso = peso_otro as u32;
        let inverso = 255 - peso;
        let canal = |a: u8, b: u8| ((a as u32 * inverso + b as u32 * peso + 127) / 255) as u8;
        Color::new(
            canal(self.r, otro.r),
            canal(self.g, otro.g),
            canal(self.b, otro.b),
        )
    }

    #[allow(dead_code)]
    pub fn aclarar(self, cantidad: u8) -> Color {
        self.mezclar(Color::new(255, 255, 255), cantidad)
    }

    #[allow(dead_code)]
    pub fn oscurecer(self, cantidad: u8) -> Color {
        self.mezclar(Color::new(0, 0, 0), cantidad)
    }

    pub fn hex(self) -> String {
        format!("#{:02X}{:02X}{:02X}", self.r, self.g, self.b)
    }
}

pub const ACENTO_POR_DEFECTO: Color = Color::new(96, 214, 138);

/// Paleta de colores predefinidos del HUD.
pub const PALETA: [(Color, &str); 8] = [
    (ACENTO_POR_DEFECTO, "moo green"),
    (Color::new(155, 110, 240), "slinky purple"),
    (Color::new(78, 200, 236), "cyan"),
    (Color::new(92, 146, 255), "blue"),
    (Color::new(240, 112, 182), "pink"),
    (Color::new(246, 162, 84), "orange"),
    (Color::new(238, 92, 92), "red"),
    (Color::new(234, 240, 238), "white"),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Posicion {
    pub x: i32,
    pub y: i32,
}

impl Posicion {
    /// `-1, -1` significa posición automática (esquina por defecto).
    pub const AUTO: Self = Self { x: -1, y: -1 };

    pub fn definida(self) -> bool {
        self.x >= 0 && self.y >= 0
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Config {
    pub(crate) visuales: crate::visuales::Ajustes,
    pub watermark: bool,
    pub arraylist: bool,
    pub keystrokes: bool,
    pub acento: Color,
    pub pos_watermark: Posicion,
    pub pos_arraylist: Posicion,
    pub pos_keystrokes: Posicion,
    pub pos_debug: Posicion,
    pub pos_notifications: Posicion,
    pub modulos: Vec<bool>,
    pub auto_clicker_activacion: ActivacionAutoClicker,
    pub auto_clicker_cps_modo: CpsAutoClicker,
    pub auto_clicker_patron: PatronClic,
    pub auto_clicker_randomize: bool,
    pub auto_clicker_simular_agotamiento: bool,
    pub auto_clicker_cps: u32,
    pub auto_clicker_min_cps: u32,
    pub auto_clicker_max_cps: u32,
    pub auto_clicker_key: u32,
    pub aim_modo: ModoAim,
    pub aim_normal: AjustesAim,
    pub aim_silent: AjustesAim,
    pub aim_human: AjustesAim,
    pub jump_reset_chance_pct: u32,
    pub jump_reset_accuracy_min_pct: u32,
    pub jump_reset_accuracy_max_pct: u32,
    pub jump_reset_delay_ms: u32,
    pub jump_reset_max_wait_ms: u32,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            watermark: true,
            arraylist: true,
            keystrokes: true,
            acento: ACENTO_POR_DEFECTO,
            pos_watermark: Posicion::AUTO,
            pos_arraylist: Posicion::AUTO,
            pos_keystrokes: Posicion::AUTO,
            pos_debug: Posicion::AUTO,
            pos_notifications: Posicion::AUTO,
            visuales: Default::default(),
            modulos: vec![false; MODULOS.len()],
            auto_clicker_activacion: ActivacionAutoClicker::Hold,
            auto_clicker_cps_modo: CpsAutoClicker::Fixed,
            auto_clicker_patron: PatronClic::Regular,
            auto_clicker_randomize: false,
            auto_clicker_simular_agotamiento: false,
            auto_clicker_cps: CPS_POR_DEFECTO,
            auto_clicker_min_cps: 8,
            auto_clicker_max_cps: 12,
            auto_clicker_key: TECLA_AUTO_CLICKER_POR_DEFECTO,
            aim_modo: ModoAim::Normal,
            aim_normal: AjustesAim::NORMAL,
            aim_silent: AjustesAim::SILENT,
            aim_human: AjustesAim::HUMAN,
            jump_reset_chance_pct: 100,
            jump_reset_accuracy_min_pct: 100,
            jump_reset_accuracy_max_pct: 100,
            jump_reset_delay_ms: 0,
            jump_reset_max_wait_ms: 180,
        }
    }
}

/// Extrae el valor textual de una clave plana del JSON de configuración.
fn leer_valor<'a>(texto: &'a str, clave: &str) -> Option<&'a str> {
    let patron = format!("\"{clave}\"");
    let mut desde = 0usize;
    while let Some(pos) = texto[desde..].find(&patron) {
        let inicio = desde + pos + patron.len();
        let resto = texto[inicio..].trim_start();
        if let Some(resto) = resto.strip_prefix(':') {
            let valor = resto.trim_start();
            let fin = valor
                .find(|c| c == ',' || c == '}' || c == '\n' || c == '\r')
                .unwrap_or(valor.len());
            return Some(valor[..fin].trim());
        }
        desde = inicio;
    }
    None
}

fn leer_bool(texto: &str, clave: &str) -> Option<bool> {
    let valor = leer_valor(texto, clave)?;
    if valor.starts_with("true") {
        Some(true)
    } else if valor.starts_with("false") {
        Some(false)
    } else {
        None
    }
}

fn leer_entero(texto: &str, clave: &str) -> Option<i32> {
    leer_valor(texto, clave)?.parse::<i32>().ok()
}

impl Config {
    pub fn parsear(texto: &str) -> Self {
        let mut cfg = Self::default();
        cfg.visuales.cargar(texto, |key| leer_entero(texto, key));
        if let Some(v) = leer_bool(texto, "watermark") {
            cfg.watermark = v;
        }
        if let Some(v) = leer_bool(texto, "arraylist") {
            cfg.arraylist = v;
        }
        if let Some(v) = leer_bool(texto, "keystrokes") {
            cfg.keystrokes = v;
        }
        if let Some(v) = leer_entero(texto, "accent_r") {
            cfg.acento.r = v.clamp(0, 255) as u8;
        }
        if let Some(v) = leer_entero(texto, "accent_g") {
            cfg.acento.g = v.clamp(0, 255) as u8;
        }
        if let Some(v) = leer_entero(texto, "accent_b") {
            cfg.acento.b = v.clamp(0, 255) as u8;
        }
        for (clave, campo) in [
            ("watermark_x", &mut cfg.pos_watermark.x),
            ("watermark_y", &mut cfg.pos_watermark.y),
            ("arraylist_x", &mut cfg.pos_arraylist.x),
            ("arraylist_y", &mut cfg.pos_arraylist.y),
            ("keystrokes_x", &mut cfg.pos_keystrokes.x),
            ("keystrokes_y", &mut cfg.pos_keystrokes.y),
            ("notifications_x", &mut cfg.pos_notifications.x),
            ("notifications_y", &mut cfg.pos_notifications.y),
            ("debug_x", &mut cfg.pos_debug.x),
            ("debug_y", &mut cfg.pos_debug.y),
        ] {
            if let Some(v) = leer_entero(texto, clave) {
                *campo = v;
            }
        }
        if let Some(v) = leer_entero(texto, "auto_clicker_cps") {
            cfg.auto_clicker_cps = (v.max(CPS_MINIMO as i32) as u32).min(CPS_MAXIMO);
        }
        cfg.auto_clicker_activacion = match leer_valor(texto, "auto_clicker_activacion") {
            Some("\"toggle\"") => ActivacionAutoClicker::Toggle,
            _ => ActivacionAutoClicker::Hold,
        };
        cfg.auto_clicker_cps_modo = match leer_valor(texto, "auto_clicker_cps_modo") {
            Some("\"range\"") => CpsAutoClicker::Range,
            _ => CpsAutoClicker::Fixed,
        };
        cfg.auto_clicker_patron = match leer_valor(texto, "auto_clicker_patron") {
            Some("\"jitter\"") => PatronClic::Jitter,
            _ => PatronClic::Regular,
        };
        cfg.auto_clicker_randomize = leer_bool(texto, "auto_clicker_randomize").unwrap_or(false);
        cfg.auto_clicker_simular_agotamiento =
            leer_bool(texto, "auto_clicker_simular_agotamiento").unwrap_or(false);
        if let Some(v) = leer_entero(texto, "auto_clicker_min_cps") {
            cfg.auto_clicker_min_cps = v.clamp(CPS_MINIMO as i32, CPS_MAXIMO as i32) as u32;
        }
        if let Some(v) = leer_entero(texto, "auto_clicker_max_cps") {
            cfg.auto_clicker_max_cps = v.clamp(CPS_MINIMO as i32, CPS_MAXIMO as i32) as u32;
        }
        if cfg.auto_clicker_min_cps > cfg.auto_clicker_max_cps {
            std::mem::swap(&mut cfg.auto_clicker_min_cps, &mut cfg.auto_clicker_max_cps);
        }
        if let Some(v) = leer_entero(texto, "auto_clicker_key") {
            if tecla_auto_clicker_valida(v as u32) {
                cfg.auto_clicker_key = v as u32;
            }
        }
        cfg.aim_modo = match leer_valor(texto, "aim_modo") {
            Some("\"silent\"") => ModoAim::Silent,
            Some("\"human\"") => ModoAim::Human,
            _ => ModoAim::Normal,
        };
        for (modo, ajustes) in [
            (ModoAim::Normal, &mut cfg.aim_normal),
            (ModoAim::Silent, &mut cfg.aim_silent),
            (ModoAim::Human, &mut cfg.aim_human),
        ] {
            let prefijo = format!("aim_{}", modo.clave());
            for (sufijo, campo) in [
                ("fov", &mut ajustes.fov_grados),
                ("alcance", &mut ajustes.alcance_decimas),
                ("yaw", &mut ajustes.yaw_decimas),
                ("pitch", &mut ajustes.pitch_decimas),
                ("reaccion", &mut ajustes.reaccion_ms),
                ("variacion", &mut ajustes.variacion_pct),
            ] {
                if let Some(v) = leer_entero(texto, &format!("{prefijo}_{sufijo}")) {
                    *campo = v.max(0) as u32;
                }
            }
            ajustes.limitar();
        }
        for (clave, campo) in [
            ("jump_reset_chance_pct", &mut cfg.jump_reset_chance_pct),
            (
                "jump_reset_accuracy_min_pct",
                &mut cfg.jump_reset_accuracy_min_pct,
            ),
            (
                "jump_reset_accuracy_max_pct",
                &mut cfg.jump_reset_accuracy_max_pct,
            ),
        ] {
            if let Some(v) = leer_entero(texto, clave) {
                *campo = v.clamp(0, 100) as u32;
            }
        }
        cfg.jump_reset_accuracy_min_pct = cfg
            .jump_reset_accuracy_min_pct
            .min(cfg.jump_reset_accuracy_max_pct);
        if let Some(v) = leer_entero(texto, "jump_reset_delay_ms") {
            cfg.jump_reset_delay_ms = v.clamp(0, JUMP_RESET_ESPERA_MAX as i32) as u32;
        }
        if let Some(v) = leer_entero(texto, "jump_reset_max_wait_ms") {
            cfg.jump_reset_max_wait_ms = v.clamp(0, JUMP_RESET_ESPERA_MAX as i32) as u32;
        }
        cfg.jump_reset_delay_ms = cfg.jump_reset_delay_ms.min(cfg.jump_reset_max_wait_ms);
        for (i, modulo) in MODULOS.iter().enumerate() {
            let clave = format!("mod_{}", modulo.id);
            if let Some(v) = leer_bool(texto, &clave) {
                if let Some(campo) = cfg.modulos.get_mut(i) {
                    *campo = v;
                }
            }
        }
        if cfg.aim_modo == ModoAim::Silent {
            if let Some(i) = crate::modules::indice_por_id("aim_assist") {
                cfg.modulos[i] = false;
            }
        }
        if leer_bool(texto, "arraylist").is_none() {
            cfg.arraylist = leer_bool(texto, "mod_mod_overlay").unwrap_or(cfg.arraylist);
        }
        for id in ["gui", "mod_overlay"] {
            if let Some(i) = crate::modules::indice_por_id(id) {
                cfg.modulos[i] = false;
            }
        }
        cfg
    }

    pub fn a_json(&self) -> String {
        let mut salida = String::from("{\n");
        self.visuales.escribir(&mut salida);
        salida.push_str(&format!("  \"watermark\": {},\n", self.watermark));
        salida.push_str(&format!("  \"arraylist\": {},\n", self.arraylist));
        salida.push_str(&format!("  \"keystrokes\": {},\n", self.keystrokes));
        salida.push_str(&format!("  \"accent_r\": {},\n", self.acento.r));
        salida.push_str(&format!("  \"accent_g\": {},\n", self.acento.g));
        salida.push_str(&format!("  \"accent_b\": {},\n", self.acento.b));
        for (clave, pos) in [
            ("watermark", self.pos_watermark),
            ("arraylist", self.pos_arraylist),
            ("keystrokes", self.pos_keystrokes),
            ("notifications", self.pos_notifications),
            ("debug", self.pos_debug),
        ] {
            salida.push_str(&format!("  \"{clave}_x\": {},\n", pos.x));
            salida.push_str(&format!("  \"{clave}_y\": {},\n", pos.y));
        }
        salida.push_str(&format!(
            "  \"auto_clicker_cps\": {},\n",
            self.auto_clicker_cps.clamp(CPS_MINIMO, CPS_MAXIMO)
        ));
        let activacion = match self.auto_clicker_activacion {
            ActivacionAutoClicker::Hold => "hold",
            ActivacionAutoClicker::Toggle => "toggle",
        };
        let cps_modo = match self.auto_clicker_cps_modo {
            CpsAutoClicker::Fixed => "fixed",
            CpsAutoClicker::Range => "range",
        };
        let patron = match self.auto_clicker_patron {
            PatronClic::Regular => "regular",
            PatronClic::Jitter => "jitter",
        };
        salida.push_str(&format!(
            "  \"auto_clicker_activacion\": \"{activacion}\",\n"
        ));
        salida.push_str(&format!("  \"auto_clicker_cps_modo\": \"{cps_modo}\",\n"));
        salida.push_str(&format!("  \"auto_clicker_patron\": \"{patron}\",\n"));
        salida.push_str(&format!(
            "  \"auto_clicker_randomize\": {},\n",
            self.auto_clicker_randomize
        ));
        salida.push_str(&format!(
            "  \"auto_clicker_simular_agotamiento\": {},\n",
            self.auto_clicker_simular_agotamiento
        ));
        let minimo = self.auto_clicker_min_cps.clamp(CPS_MINIMO, CPS_MAXIMO);
        let maximo = self.auto_clicker_max_cps.clamp(minimo, CPS_MAXIMO);
        salida.push_str(&format!("  \"auto_clicker_min_cps\": {minimo},\n"));
        salida.push_str(&format!("  \"auto_clicker_max_cps\": {maximo},\n"));
        let tecla = if tecla_auto_clicker_valida(self.auto_clicker_key) {
            self.auto_clicker_key
        } else {
            TECLA_AUTO_CLICKER_POR_DEFECTO
        };
        salida.push_str(&format!("  \"auto_clicker_key\": {tecla},\n"));
        salida.push_str(&format!("  \"aim_modo\": \"{}\",\n", self.aim_modo.clave()));
        for (modo, mut ajustes) in [
            (ModoAim::Normal, self.aim_normal),
            (ModoAim::Silent, self.aim_silent),
            (ModoAim::Human, self.aim_human),
        ] {
            ajustes.limitar();
            let prefijo = format!("aim_{}", modo.clave());
            for (sufijo, valor) in [
                ("fov", ajustes.fov_grados),
                ("alcance", ajustes.alcance_decimas),
                ("yaw", ajustes.yaw_decimas),
                ("pitch", ajustes.pitch_decimas),
                ("reaccion", ajustes.reaccion_ms),
                ("variacion", ajustes.variacion_pct),
            ] {
                salida.push_str(&format!("  \"{prefijo}_{sufijo}\": {valor},\n"));
            }
        }
        let chance = self.jump_reset_chance_pct.min(100);
        let accuracy_max = self.jump_reset_accuracy_max_pct.min(100);
        let accuracy_min = self.jump_reset_accuracy_min_pct.min(accuracy_max);
        salida.push_str(&format!("  \"jump_reset_chance_pct\": {chance},\n"));
        salida.push_str(&format!(
            "  \"jump_reset_accuracy_min_pct\": {accuracy_min},\n"
        ));
        salida.push_str(&format!(
            "  \"jump_reset_accuracy_max_pct\": {accuracy_max},\n"
        ));
        let espera = self.jump_reset_max_wait_ms.min(JUMP_RESET_ESPERA_MAX);
        let retraso = self.jump_reset_delay_ms.min(espera);
        salida.push_str(&format!("  \"jump_reset_delay_ms\": {retraso},\n"));
        salida.push_str(&format!("  \"jump_reset_max_wait_ms\": {espera},\n"));
        for (i, modulo) in MODULOS.iter().enumerate() {
            let activo = if modulo.id == "mod_overlay" {
                self.arraylist
            } else {
                self.modulos.get(i).copied().unwrap_or(false)
            };
            let coma = if i + 1 == MODULOS.len() { "" } else { "," };
            salida.push_str(&format!("  \"mod_{}\": {}{coma}\n", modulo.id, activo));
        }
        salida.push_str("}\n");
        salida
    }

    /// Mantiene el estado del módulo, su posición y sus favoritos.
    pub fn restablecer_modulo(&mut self, id: &str) {
        self.visuales.restablecer(id);
        let base = Self::default();
        match id {
            "gui" => self.keystrokes = base.keystrokes,
            "mod_overlay" => self.watermark = base.watermark,
            "auto_clicker" => {
                self.auto_clicker_activacion = base.auto_clicker_activacion;
                self.auto_clicker_cps_modo = base.auto_clicker_cps_modo;
                self.auto_clicker_patron = base.auto_clicker_patron;
                self.auto_clicker_randomize = base.auto_clicker_randomize;
                self.auto_clicker_simular_agotamiento = base.auto_clicker_simular_agotamiento;
                self.auto_clicker_cps = base.auto_clicker_cps;
                self.auto_clicker_min_cps = base.auto_clicker_min_cps;
                self.auto_clicker_max_cps = base.auto_clicker_max_cps;
                self.auto_clicker_key = base.auto_clicker_key;
            }
            "aim_assist" => {
                self.aim_modo = base.aim_modo;
                self.aim_normal = base.aim_normal;
                self.aim_silent = base.aim_silent;
                self.aim_human = base.aim_human;
            }
            "jump_reset" => {
                self.jump_reset_chance_pct = base.jump_reset_chance_pct;
                self.jump_reset_accuracy_min_pct = base.jump_reset_accuracy_min_pct;
                self.jump_reset_accuracy_max_pct = base.jump_reset_accuracy_max_pct;
                self.jump_reset_delay_ms = base.jump_reset_delay_ms;
                self.jump_reset_max_wait_ms = base.jump_reset_max_wait_ms;
            }
            _ => {}
        }
    }

    pub fn ajustes_aim(&self, modo: ModoAim) -> &AjustesAim {
        match modo {
            ModoAim::Normal => &self.aim_normal,
            ModoAim::Silent => &self.aim_silent,
            ModoAim::Human => &self.aim_human,
        }
    }

    pub fn ajustes_aim_mut(&mut self, modo: ModoAim) -> &mut AjustesAim {
        match modo {
            ModoAim::Normal => &mut self.aim_normal,
            ModoAim::Silent => &mut self.aim_silent,
            ModoAim::Human => &mut self.aim_human,
        }
    }

    pub fn activo_hud(&self, indice: usize) -> bool {
        match indice {
            0 => self.watermark,
            1 => self.arraylist,
            _ => self.keystrokes,
        }
    }

    pub fn alternar_hud(&mut self, indice: usize) {
        match indice {
            0 => self.watermark = !self.watermark,
            1 => self.arraylist = !self.arraylist,
            2 => self.keystrokes = !self.keystrokes,
            _ => {}
        }
    }

    pub fn modulo_activo(&self, indice: usize) -> bool {
        let Some(modulo) = MODULOS.get(indice) else {
            return false;
        };
        if modulo.id == "mod_overlay" {
            return self.arraylist;
        }
        self.modulo_disponible(indice) && self.modulos.get(indice).copied().unwrap_or(false)
    }

    pub fn modulo_disponible(&self, indice: usize) -> bool {
        MODULOS.get(indice).is_some_and(|modulo| {
            modulo.disponible()
                && (modulo.id != "aim_assist"
                    || self.aim_modo != ModoAim::Silent
                    || crate::modules::silent_disponible())
        })
    }

    pub fn activo(&self, id: &str) -> bool {
        crate::modules::indice_por_id(id).is_some_and(|i| self.modulo_activo(i))
    }

    pub fn alternar_modulo(&mut self, indice: usize) -> bool {
        let Some(modulo) = MODULOS.get(indice) else {
            return false;
        };
        if modulo.id == "mod_overlay" {
            self.alternar_hud(1);
            return self.arraylist;
        }
        if !self.modulo_disponible(indice) || modulo.id == "gui" {
            return false;
        }
        if let Some(activo) = self.modulos.get_mut(indice) {
            *activo = !*activo;
            *activo
        } else {
            false
        }
    }

    pub fn pos_hud(&self, indice: usize) -> Posicion {
        match indice {
            0 => self.pos_watermark,
            1 => self.pos_arraylist,
            3 => self.pos_debug,
            4 => self.pos_notifications,
            _ => self.pos_keystrokes,
        }
    }

    pub fn fijar_pos_hud(&mut self, indice: usize, x: i32, y: i32) {
        let pos = Posicion { x, y };
        match indice {
            0 => self.pos_watermark = pos,
            1 => self.pos_arraylist = pos,
            2 => self.pos_keystrokes = pos,
            3 => self.pos_debug = pos,
            4 => self.pos_notifications = pos,
            _ => {}
        }
    }

    pub fn auto_clicker_activo(&self) -> bool {
        self.modulos
            .get(crate::modules::indice_por_id("auto_clicker").unwrap_or(usize::MAX))
            .copied()
            .unwrap_or(false)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn la_configuracion_por_defecto_conserva_los_valores_esperados() {
        let cfg = Config::default();
        assert!(cfg.watermark && cfg.arraylist && cfg.keystrokes);
        assert_eq!(cfg.acento, ACENTO_POR_DEFECTO);
        assert_eq!(cfg.modulos.len(), MODULOS.len());
        assert!(cfg.modulos.iter().all(|activo| !*activo));
        assert_eq!(Config::parsear("{}"), cfg);
        assert_eq!(Config::parsear("texto inválido"), cfg);
    }

    #[test]
    fn la_configuracion_ida_y_vuelta_conserva_todo() {
        let mut cfg = Config {
            watermark: false,
            arraylist: true,
            keystrokes: false,
            acento: Color::new(240, 112, 182),
            pos_watermark: Posicion { x: 120, y: 80 },
            pos_arraylist: Posicion { x: 900, y: 20 },
            pos_keystrokes: Posicion { x: 30, y: 500 },
            pos_debug: Posicion { x: 20, y: 120 },
            pos_notifications: Posicion::AUTO,
            visuales: Default::default(),
            modulos: vec![false; MODULOS.len()],
            auto_clicker_activacion: ActivacionAutoClicker::Toggle,
            auto_clicker_cps_modo: CpsAutoClicker::Range,
            auto_clicker_patron: PatronClic::Jitter,
            auto_clicker_randomize: true,
            auto_clicker_simular_agotamiento: true,
            auto_clicker_cps: 15,
            auto_clicker_min_cps: 7,
            auto_clicker_max_cps: 17,
            auto_clicker_key: 0x47,
            aim_modo: ModoAim::Human,
            aim_normal: AjustesAim {
                yaw_decimas: 35,
                ..AjustesAim::NORMAL
            },
            aim_silent: AjustesAim {
                fov_grados: 17,
                ..AjustesAim::SILENT
            },
            aim_human: AjustesAim {
                reaccion_ms: 145,
                variacion_pct: 26,
                ..AjustesAim::HUMAN
            },
            jump_reset_chance_pct: 80,
            jump_reset_accuracy_min_pct: 45,
            jump_reset_accuracy_max_pct: 95,
            jump_reset_delay_ms: 40,
            jump_reset_max_wait_ms: 250,
        };
        cfg.alternar_modulo(2);
        cfg.alternar_modulo(30);
        let json = cfg.a_json();
        assert_eq!(Config::parsear(&json), cfg);
        assert!(json.contains("\"watermark\": false"));
        assert!(json.contains("\"arraylist\": true"));
        assert!(json.contains("\"keystrokes\": false"));
        assert!(json.contains("\"accent_r\": 240"));
        assert!(json.contains("\"mod_auto_clicker\": true"));
        assert!(json.contains("\"auto_clicker_cps\": 15"));
        assert!(json.contains("\"auto_clicker_activacion\": \"toggle\""));
        assert!(json.contains("\"auto_clicker_cps_modo\": \"range\""));
        assert!(json.contains("\"auto_clicker_patron\": \"jitter\""));
        assert!(json.contains("\"auto_clicker_randomize\": true"));
        assert!(json.contains("\"auto_clicker_simular_agotamiento\": true"));
        assert!(json.contains("\"auto_clicker_min_cps\": 7"));
        assert!(json.contains("\"auto_clicker_max_cps\": 17"));
        assert!(json.contains("\"auto_clicker_key\": 71"));
        assert!(json.contains("\"aim_modo\": \"human\""));
        assert!(json.contains("\"aim_normal_yaw\": 35"));
        assert!(json.contains("\"aim_silent_fov\": 17"));
        assert!(json.contains("\"aim_human_reaccion\": 145"));
        assert!(json.contains("\"aim_human_variacion\": 26"));
        assert!(json.contains("\"jump_reset_chance_pct\": 80"));
        assert!(json.contains("\"jump_reset_accuracy_min_pct\": 45"));
        assert!(json.contains("\"jump_reset_accuracy_max_pct\": 95"));
        assert!(json.contains("\"jump_reset_delay_ms\": 40"));
        assert!(json.contains("\"jump_reset_max_wait_ms\": 250"));
        assert!(serde_json::from_str::<serde_json::Value>(&json).is_ok());
        // Un JSON viejo sin los campos nuevos mantiene los valores por defecto.
        let viejo = "{\"watermark\": true, \"arraylist\": false, \"keystrokes\": false}";
        let parcial = Config::parsear(viejo);
        assert!(parcial.watermark && !parcial.arraylist && !parcial.keystrokes);
        assert_eq!(parcial.acento, ACENTO_POR_DEFECTO);
        assert_eq!(parcial.auto_clicker_cps, CPS_POR_DEFECTO);
        assert_eq!(parcial.auto_clicker_activacion, ActivacionAutoClicker::Hold);
        assert_eq!(parcial.auto_clicker_cps_modo, CpsAutoClicker::Fixed);
        assert_eq!(parcial.auto_clicker_patron, PatronClic::Regular);
        assert!(!parcial.auto_clicker_randomize);
        assert!(!parcial.auto_clicker_simular_agotamiento);
        assert_eq!(parcial.auto_clicker_key, TECLA_AUTO_CLICKER_POR_DEFECTO);
        assert_eq!(parcial.aim_modo, ModoAim::Normal);
        assert_eq!(parcial.aim_normal, AjustesAim::NORMAL);
        assert_eq!(parcial.aim_silent, AjustesAim::SILENT);
        assert_eq!(parcial.aim_human, AjustesAim::HUMAN);
        assert_eq!(parcial.jump_reset_chance_pct, 100);
        assert_eq!(parcial.jump_reset_accuracy_min_pct, 100);
        assert_eq!(parcial.jump_reset_accuracy_max_pct, 100);
        assert_eq!(parcial.jump_reset_delay_ms, 0);
        assert_eq!(parcial.jump_reset_max_wait_ms, 180);
    }

    #[test]
    fn jump_reset_limita_porcentajes_al_leer_y_guardar() {
        let cfg = Config::parsear(
            r#"{"jump_reset_chance_pct":-1,"jump_reset_accuracy_min_pct":120,"jump_reset_accuracy_max_pct":65}"#,
        );
        assert_eq!(cfg.jump_reset_chance_pct, 0);
        assert_eq!(cfg.jump_reset_accuracy_min_pct, 65);
        assert_eq!(cfg.jump_reset_accuracy_max_pct, 65);

        let cfg = Config {
            jump_reset_chance_pct: 115,
            jump_reset_accuracy_min_pct: 80,
            jump_reset_accuracy_max_pct: 30,
            ..Config::default()
        };
        let json: serde_json::Value = serde_json::from_str(&cfg.a_json()).unwrap();
        assert_eq!(json["jump_reset_chance_pct"], 100);
        assert_eq!(json["jump_reset_accuracy_min_pct"], 30);
        assert_eq!(json["jump_reset_accuracy_max_pct"], 30);
    }

    #[test]
    fn jump_reset_limita_valores_y_permanece_pendiente() {
        let cfg = Config::parsear(
            r#"{"jump_reset_delay_ms":2100,"jump_reset_max_wait_ms":90,"mod_jump_reset":true}"#,
        );
        assert_eq!(cfg.jump_reset_delay_ms, 90);
        assert_eq!(cfg.jump_reset_max_wait_ms, 90);
        let indice = crate::modules::indice_por_id("jump_reset").unwrap();
        assert!(!cfg.modulo_activo(indice));
        let mut cfg = cfg;
        assert!(!cfg.alternar_modulo(indice));
        assert!(!cfg.modulo_activo(indice));
        assert_eq!(Config::parsear(&cfg.a_json()), cfg);
    }

    #[test]
    fn config_silent_no_conserva_aim_activado() {
        let cfg = Config::parsear(r#"{"aim_modo":"silent","mod_aim_assist":true}"#);
        let indice = crate::modules::indice_por_id("aim_assist").unwrap();
        assert!(!cfg.modulos[indice]);
        assert!(cfg.a_json().contains("\"mod_aim_assist\": false"));
    }

    #[test]
    fn limita_rango_y_descarta_teclas_invalidas() {
        let cfg = Config::parsear(
            r#"{"auto_clicker_min_cps":30,"auto_clicker_max_cps":-2,"auto_clicker_key":161}"#,
        );
        assert_eq!(
            (cfg.auto_clicker_min_cps, cfg.auto_clicker_max_cps),
            (1, 25)
        );
        assert_eq!(cfg.auto_clicker_key, TECLA_AUTO_CLICKER_POR_DEFECTO);
        assert!(!tecla_auto_clicker_valida(0x01));
        assert!(!tecla_auto_clicker_valida(0xa1));
        assert_eq!(nombre_tecla_auto_clicker(0x75), "f6");
        assert_eq!(nombre_tecla_auto_clicker(0x08), "backspace");
        assert_eq!(nombre_tecla_auto_clicker(0x47), "g");
    }

    #[test]
    fn aim_conserva_valores_por_modo_y_limita_entradas() {
        let mut cfg = Config::parsear(
            r#"{"aim_modo":"silent","aim_normal_fov":120,"aim_normal_alcance":-9,"aim_silent_fov":18,"aim_silent_yaw":0,"aim_human_reaccion":999,"aim_human_variacion":999}"#,
        );
        assert_eq!(cfg.aim_modo, ModoAim::Silent);
        assert_eq!(cfg.aim_normal.fov_grados, AIM_FOV_MAX);
        assert_eq!(cfg.aim_normal.alcance_decimas, AIM_ALCANCE_MIN);
        assert_eq!(cfg.aim_silent.fov_grados, 18);
        assert_eq!(cfg.aim_silent.yaw_decimas, AIM_VELOCIDAD_MIN);
        assert_eq!(cfg.aim_human.reaccion_ms, AIM_REACCION_MAX);
        assert_eq!(cfg.aim_human.variacion_pct, AIM_VARIACION_MAX);
        cfg.ajustes_aim_mut(ModoAim::Human).fov_grados = 33;
        assert_eq!(cfg.ajustes_aim(ModoAim::Human).fov_grados, 33);
        assert_eq!(cfg.ajustes_aim(ModoAim::Silent).fov_grados, 18);
        assert_eq!(Config::parsear(&cfg.a_json()), cfg);
    }

    #[test]
    fn los_colores_se_mezclan_y_se_formatean() {
        let negro = Color::new(0, 0, 0);
        let blanco = Color::new(255, 255, 255);
        assert_eq!(negro.mezclar(blanco, 0), negro);
        assert_eq!(negro.mezclar(blanco, 255), blanco);
        assert_eq!(blanco.aclarar(100), blanco);
        assert_eq!(negro.oscurecer(100), negro);
        assert_eq!(Color::new(96, 214, 138).hex(), "#60D68A");
        assert_eq!(Color::new(1, 2, 3).colorref(), 0x00030201);
        assert_eq!(PALETA[0].0, ACENTO_POR_DEFECTO);
    }

    #[test]
    fn alternar_cambia_solo_el_modulo_indicado() {
        let mut cfg = Config::default();
        cfg.alternar_hud(0);
        assert!(!cfg.watermark && cfg.arraylist && cfg.keystrokes);
        cfg.alternar_hud(2);
        assert!(!cfg.watermark && cfg.arraylist && !cfg.keystrokes);
        cfg.alternar_hud(1);
        assert!(!cfg.watermark && !cfg.arraylist && !cfg.keystrokes);
        assert!(!cfg.modulo_activo(0));
        let pendiente = crate::modules::indice_por_id("backtrack").unwrap();
        assert!(!cfg.alternar_modulo(pendiente));
        let i = crate::modules::indice_por_id("notifications").unwrap();
        assert!(cfg.alternar_modulo(i));
        assert!(cfg.modulo_activo(i));
        assert!(!cfg.modulo_activo(0));
        cfg.fijar_pos_hud(2, 44, 55);
        assert_eq!(cfg.pos_hud(2), Posicion { x: 44, y: 55 });
    }
}
