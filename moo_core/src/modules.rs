//! Catálogo con disponibilidad calculada para la instancia de juego activa.
//!
//! Los nombres, descripciones y categorías se extrajeron de `libslinky.dll`
//! y se mantienen los identificadores de las configuraciones anteriores.

use crate::bridge::{Features, HudProtocol};
use std::cell::Cell;

thread_local! {
    static PUENTE_LISTO: Cell<Option<Features>> = const { Cell::new(None) };
    static MOTIVO: Cell<Option<&'static str>> = const {Cell::new(None)};
}

pub(crate) fn motivo_puente(reason: Option<&'static str>) -> bool {
    MOTIVO.with(|prev| prev.replace(reason) != reason)
}

pub(crate) fn hud_basico() -> bool {
    PUENTE_LISTO.with(|p| p.get().is_some_and(|f| f.hud == HudProtocol::Basic))
}

pub(crate) fn preferencias_anteriores(id: &str) -> bool {
    !crate::visuales::opciones(id).is_empty()
        && !matches!(
            id,
            "gui"
                | "mod_overlay"
                | "notifications"
                | "debug"
                | "anti_debuff"
                | "fullbright"
                | "timer"
                | "no_hit_delay"
                | "no_use_delay"
                | "fast_mine"
                | "fast_place"
        )
        && extension(id) & crate::visible::VISUALS == 0
        && PUENTE_LISTO.with(|p| {
            p.get()
                .is_some_and(|f| f.hud != HudProtocol::WithPreferences)
        })
}

/// Sólo el hilo del HUD conoce el PID de la ventana que está mostrando.
pub(crate) fn actualizar_puente(listo: Option<Features>) -> bool {
    PUENTE_LISTO.with(|estado| {
        let cambio = estado.get() != listo;
        estado.set(listo);
        cambio
    })
}

pub(crate) fn silent_disponible() -> bool {
    PUENTE_LISTO.with(|estado| estado.get().is_some_and(|f| f.silent))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Categoria {
    Hud,
    Combat,
    Visual,
    Move,
    Block,
    Player,
    Utility,
}

impl Categoria {
    /// Pestañas del ClickGui, en el mismo orden en que se muestran.
    pub const TODAS: [Categoria; 7] = [
        Categoria::Hud,
        Categoria::Combat,
        Categoria::Visual,
        Categoria::Move,
        Categoria::Block,
        Categoria::Player,
        Categoria::Utility,
    ];

    pub const fn nombre(self) -> &'static str {
        match self {
            Categoria::Hud => "hud",
            Categoria::Combat => "combat",
            Categoria::Visual => "visuals",
            Categoria::Move => "move",
            Categoria::Block => "block",
            Categoria::Player => "player",
            Categoria::Utility => "others",
        }
    }

    #[allow(dead_code)]
    pub const fn indice(self) -> usize {
        match self {
            Categoria::Hud => 0,
            Categoria::Combat => 1,
            Categoria::Visual => 2,
            Categoria::Move => 3,
            Categoria::Block => 4,
            Categoria::Player => 5,
            Categoria::Utility => 6,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Modulo {
    pub id: &'static str,
    pub nombre: &'static str,
    pub descripcion: &'static str,
    pub categoria: Categoria,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Motor {
    Local,
    Pendiente,
    Puente,
}

/// Índices compartidos con el agente desde el protocolo 4. El HUD solo permite
/// activar funciones cuyo adaptador está disponible en esta instancia.
pub const EXTENSIONES: &[&str] = &[
    "fullbright",    // 0
    "no_hurt_cam",   // 1
    "auto_tool",     // 2
    "auto_weapon",   // 3
    "safe_walk",     // 4
    "bridge_assist", // 5
    "anti_debuff",   // 6
    "teams",         // 7
    "friends",       // 8
    "anti_bot",      // 9
    "weapons",       // 10
    "fast_place",    // 11
    "fast_mine",     // 12
    "no_hit_delay",  // 13
    "no_use_delay",  // 14
    "refill",        // 15
    "inv_manager",   // 16
    "chest_stealer", // 17
    "inv_walk",      // 18
    "null_move",     // 19
    "name_tags",     // 20
    "player_esp",    // 21
    "item_esp",      // 22
    "indicators",    // 23
    "pointers",      // 24
    "trajectories",  // 25
    "ping_fix",      // 26
    "block_esp",     // 27
    "chest_esp",     // 28
    "auto_soup",     // 29
    "auto_pot",      // 30
    "timer",         // 31, protocolo 6, solo en partida privada
];

pub fn extension(id: &str) -> u32 {
    EXTENSIONES
        .iter()
        .position(|&name| name == id)
        .map_or(0, |i| 1 << i)
}

pub fn activas(cfg: &crate::config::Config, inventario: bool) -> u32 {
    // Read the negotiated mask once. Only enabled switches need an ID lookup.
    let disponibles = PUENTE_LISTO
        .with(Cell::get)
        .and_then(|f| f.modules)
        .unwrap_or(0);
    if disponibles == 0 {
        return 0;
    }
    let mut bits = 0;
    for (m, &on) in MODULOS.iter().zip(&cfg.modulos) {
        if !on || !m.disponible() {
            continue;
        }
        let admite_menu = matches!(
            m.id,
            "refill" | "inv_manager" | "chest_stealer" | "inv_walk"
        );
        if !inventario || admite_menu {
            bits |= extension(m.id);
        }
    }
    bits & disponibles
}

impl Modulo {
    pub fn motor(&self) -> Motor {
        match self.id {
            "gui" | "mod_overlay" | "notifications" | "debug" | "auto_clicker" => Motor::Local,
            _ if self.requiere_puente() => Motor::Puente,
            _ => Motor::Pendiente,
        }
    }

    pub fn requiere_puente(&self) -> bool {
        matches!(
            self.id,
            "aim_assist" | "jump_reset" | "sprint" | "no_jump_delay"
        ) || extension(self.id) != 0
    }

    fn visual_del_puente(&self) -> bool {
        extension(self.id) & crate::visible::VISUALS != 0
    }

    pub fn disponible(&self) -> bool {
        if self.motor() == Motor::Local {
            return true;
        }
        PUENTE_LISTO.with(|estado| {
            estado.get().is_some_and(|f| match self.id {
                "sprint" => f.sprint,
                "no_jump_delay" => f.no_jump_delay,
                "aim_assist" | "jump_reset" => true,
                _ if f.hud == HudProtocol::Unsupported && self.visual_del_puente() => false,
                _ => f.modules.unwrap_or(0) & extension(self.id) != 0,
            })
        })
    }

    pub fn solo_local(&self) -> bool {
        matches!(
            self.id,
            "auto_pot" | "auto_soup" | "refill" | "inv_manager" | "chest_stealer" | "timer"
        )
    }

    pub fn estado_puente(&self) -> &'static str {
        match PUENTE_LISTO.with(Cell::get) {
            None => MOTIVO.with(Cell::get).unwrap_or("bridge off"),
            Some(f)
                if (f.hud == HudProtocol::Unsupported && self.visual_del_puente())
                    || !f.silent
                    || (f.modules.is_none() && extension(self.id) != 0) =>
            {
                "update"
            }
            Some(_) if self.solo_local() => "local only",
            Some(_) => "unavailable",
        }
    }

    pub fn detalle_estado(&self) -> &'static str {
        if self.disponible() || self.id == "no_hurt_cam" {
            return self.descripcion;
        }
        if !self.requiere_puente() {
            return "not implemented in standalone MooClient. restarting Lunar will not enable this module.";
        }
        match self.estado_puente() {
            "join world" => "bridge connected. join a world to enable this module.",
            "starting" => "the game is still loading. waiting for a world.",
            "unavailable" => "the game did not report support for this module.",
            "local only" => "requires a compatible private single-player world with LAN off.",
            "stale" => "the game stopped responding. waiting for a fresh update.",
            "bridge error" => "the game bridge reported an error. restart Lunar from MooClient.",
            _ => "close Lunar and its launcher, then select MooClient before starting the game.",
        }
    }
}

/// Mantener los índices existentes al añadir entradas al final del catálogo.
pub static MODULOS: [Modulo; 69] = [
    // Combat (17)
    Modulo {
        id: "aim_assist",
        nombre: "aim assist",
        descripcion: "pulls your crosshair towards other players.",
        categoria: Categoria::Combat,
    },
    Modulo {
        id: "auto_block",
        nombre: "auto block",
        descripcion: "blocks your sword for you in combat.",
        categoria: Categoria::Combat,
    },
    Modulo {
        id: "auto_clicker",
        nombre: "auto clicker",
        descripcion: "hold left-click or toggle with the assigned key.",
        categoria: Categoria::Combat,
    },
    Modulo {
        id: "auto_weapon",
        nombre: "auto weapon",
        descripcion: "selects a sword when attacking a player. release to restore your slot.",
        categoria: Categoria::Combat,
    },
    Modulo {
        id: "backtrack",
        nombre: "backtrack",
        descripcion: "uses lag to make players easier to hit.",
        categoria: Categoria::Combat,
    },
    Modulo {
        id: "criticals",
        nombre: "criticals",
        descripcion: "increases chance of landing critical hits.",
        categoria: Categoria::Combat,
    },
    Modulo {
        id: "hit_select",
        nombre: "hit select",
        descripcion: "perfectly times your hits.",
        categoria: Categoria::Combat,
    },
    Modulo {
        id: "hitboxes",
        nombre: "hitboxes",
        descripcion: "expands hitboxes of other players.",
        categoria: Categoria::Combat,
    },
    Modulo {
        id: "knockback_delay",
        nombre: "knockback delay",
        descripcion: "delays your knockback in certain scenarios.",
        categoria: Categoria::Combat,
    },
    Modulo {
        id: "knockback_displace",
        nombre: "knockback displace",
        descripcion: "allows dealing knockback at a different angle.",
        categoria: Categoria::Combat,
    },
    Modulo {
        id: "lag_range",
        nombre: "lag range",
        descripcion: "uses lag to stay out of target range.",
        categoria: Categoria::Combat,
    },
    Modulo {
        id: "piercing",
        nombre: "piercing",
        descripcion: "allows hitting entities through obstructions.",
        categoria: Categoria::Combat,
    },
    Modulo {
        id: "reach",
        nombre: "reach",
        descripcion: "increases your melee range.",
        categoria: Categoria::Combat,
    },
    Modulo {
        id: "sprint_reset",
        nombre: "sprint reset",
        descripcion: "resets your sprint state to deal more knockback.",
        categoria: Categoria::Combat,
    },
    Modulo {
        id: "timer_range",
        nombre: "timer range",
        descripcion: "abuses timer lag to teleport you.",
        categoria: Categoria::Combat,
    },
    Modulo {
        id: "velocity",
        nombre: "velocity",
        descripcion: "reduces the amount of knockback you take.",
        categoria: Categoria::Combat,
    },
    Modulo {
        id: "weapons",
        nombre: "weapons",
        descripcion: "only assist aim while holding a sword or axe.",
        categoria: Categoria::Combat,
    },
    // Visual (15)
    Modulo {
        id: "anti_debuff",
        nombre: "anti debuff",
        descripcion: "reduces nausea distortion without changing active effects.",
        categoria: Categoria::Visual,
    },
    Modulo {
        id: "block_esp",
        nombre: "block esp",
        descripcion: "shows the block under your crosshair.",
        categoria: Categoria::Visual,
    },
    Modulo {
        id: "chams",
        nombre: "chams",
        descripcion: "renders players behind blocks.",
        categoria: Categoria::Visual,
    },
    Modulo {
        id: "chest_esp",
        nombre: "chest esp",
        descripcion: "marks visible containers. choose their types and colors below.",
        categoria: Categoria::Visual,
    },
    Modulo {
        id: "free_look",
        nombre: "free look",
        descripcion: "freely move the camera around.",
        categoria: Categoria::Visual,
    },
    Modulo {
        id: "gui",
        nombre: "gui · keystrokes",
        descripcion: "customize the key display here. left-click GUI in Visuals to edit the HUD.",
        categoria: Categoria::Visual,
    },
    Modulo {
        id: "indicators",
        nombre: "indicators",
        descripcion: "filters visible projectiles by type and estimated approach.",
        categoria: Categoria::Visual,
    },
    Modulo {
        id: "item_esp",
        nombre: "item esp",
        descripcion: "highlights dropped items.",
        categoria: Categoria::Visual,
    },
    Modulo {
        id: "mod_overlay",
        nombre: "mod overlay",
        descripcion: "displays a list of all active mods.",
        categoria: Categoria::Visual,
    },
    Modulo {
        id: "name_tags",
        nombre: "name tags",
        descripcion: "customizes visible labels, health and equipment when available.",
        categoria: Categoria::Visual,
    },
    Modulo {
        id: "no_hurt_cam",
        nombre: "no hurt cam",
        descripcion: "use the Hurt Cam setting in Lunar to disable damage tilt.",
        categoria: Categoria::Visual,
    },
    Modulo {
        id: "notifications",
        nombre: "notifications",
        descripcion: "informs you when certain actions are performed.",
        categoria: Categoria::Visual,
    },
    Modulo {
        id: "player_esp",
        nombre: "player esp",
        descripcion: "marks visible players. use first person if F5 camera data is unavailable.",
        categoria: Categoria::Visual,
    },
    Modulo {
        id: "pointers",
        nombre: "pointers",
        descripcion: "places an arrow or dot below visible players.",
        categoria: Categoria::Visual,
    },
    Modulo {
        id: "trajectories",
        nombre: "trajectories",
        descripcion: "predicts the trajectory of the item in your hand.",
        categoria: Categoria::Visual,
    },
    // Move (10)
    Modulo {
        id: "fast_accel",
        nombre: "fast accel",
        descripcion: "speeds up acceleration.",
        categoria: Categoria::Move,
    },
    Modulo {
        id: "instant_stop",
        nombre: "instant stop",
        descripcion: "instantly stops moving when move keys are released.",
        categoria: Categoria::Move,
    },
    Modulo {
        id: "inv_walk",
        nombre: "inv walk",
        descripcion: "allows moving in inventory.",
        categoria: Categoria::Move,
    },
    Modulo {
        id: "keep_sprint",
        nombre: "keep sprint",
        descripcion: "keeps your sprint speed when attacking players.",
        categoria: Categoria::Move,
    },
    Modulo {
        id: "no_jump_delay",
        nombre: "no jump delay",
        descripcion: "removes cooldown when holding jump key.",
        categoria: Categoria::Move,
    },
    Modulo {
        id: "no_slow",
        nombre: "no slow",
        descripcion: "removes slowdown while using items.",
        categoria: Categoria::Move,
    },
    Modulo {
        id: "null_move",
        nombre: "null move",
        descripcion: "makes it easier to switch move direction instantly.",
        categoria: Categoria::Move,
    },
    Modulo {
        id: "safe_walk",
        nombre: "safe walk",
        descripcion: "prevents you from walking off ledges.",
        categoria: Categoria::Move,
    },
    Modulo {
        id: "sprint",
        nombre: "sprint",
        descripcion: "automatically sprints for you.",
        categoria: Categoria::Move,
    },
    Modulo {
        id: "strafe",
        nombre: "strafe",
        descripcion: "allows faster strafing.",
        categoria: Categoria::Move,
    },
    // Block (7)
    Modulo {
        id: "auto_tool",
        nombre: "auto tool",
        descripcion: "selects the best tool when digging.",
        categoria: Categoria::Block,
    },
    Modulo {
        id: "block_in",
        nombre: "block in",
        descripcion: "places blocks around you.",
        categoria: Categoria::Block,
    },
    Modulo {
        id: "bridge_assist",
        nombre: "bridge assist",
        descripcion: "sneaks and unsneaks for you while bridging.",
        categoria: Categoria::Block,
    },
    Modulo {
        id: "clutch",
        nombre: "clutch",
        descripcion: "clutches for you when falling.",
        categoria: Categoria::Block,
    },
    Modulo {
        id: "fast_mine",
        nombre: "fast mine",
        descripcion: "reduces the pause between breaking blocks.",
        categoria: Categoria::Block,
    },
    Modulo {
        id: "fast_place",
        nombre: "fast place",
        descripcion: "allows placing blocks faster.",
        categoria: Categoria::Block,
    },
    Modulo {
        id: "ghost_hand",
        nombre: "ghost hand",
        descripcion: "allows interacting with blocks through entities.",
        categoria: Categoria::Block,
    },
    // Player y Others (9 + 9)
    Modulo {
        id: "anti_bot",
        nombre: "anti bot",
        descripcion: "skip new or invalid player entries while aiming.",
        categoria: Categoria::Utility,
    },
    Modulo {
        id: "auto_pot",
        nombre: "auto pot",
        descripcion: "drink a healing potion at half health. private local worlds only.",
        categoria: Categoria::Player,
    },
    Modulo {
        id: "auto_rod",
        nombre: "auto rod",
        descripcion: "throws your fishing rod for you.",
        categoria: Categoria::Player,
    },
    Modulo {
        id: "auto_soup",
        nombre: "auto soup",
        descripcion: "eat soup when hungry. private local worlds only.",
        categoria: Categoria::Player,
    },
    Modulo {
        id: "blink",
        nombre: "blink",
        descripcion: "simulates teleporting using lag.",
        categoria: Categoria::Utility,
    },
    Modulo {
        id: "chest_stealer",
        nombre: "chest stealer",
        descripcion:
            "open a normal chest in a private world and release the controls to transfer stacks.",
        categoria: Categoria::Utility,
    },
    Modulo {
        id: "debug",
        nombre: "debug",
        descripcion: "shows CPS, resolution and visual frame status on the HUD.",
        categoria: Categoria::Utility,
    },
    Modulo {
        id: "fake_lag",
        nombre: "fake lag",
        descripcion: "adds an artificial delay to your packets.",
        categoria: Categoria::Utility,
    },
    Modulo {
        id: "friends",
        nombre: "friends",
        descripcion: "press pick block on a player to toggle friendship for this world.",
        categoria: Categoria::Utility,
    },
    Modulo {
        id: "inv_manager",
        nombre: "inv manager",
        descripcion: "compact your open inventory in a private local world.",
        categoria: Categoria::Player,
    },
    Modulo {
        id: "item_use_fix",
        nombre: "item use fix",
        descripcion: "allows using items while breaking blocks.",
        categoria: Categoria::Player,
    },
    Modulo {
        id: "no_hit_delay",
        nombre: "no hit delay",
        descripcion: "removes the short delay after a missed attack.",
        categoria: Categoria::Player,
    },
    Modulo {
        id: "no_item_release",
        nombre: "no item release",
        descripcion: "hides item release from server.",
        categoria: Categoria::Player,
    },
    Modulo {
        id: "no_use_delay",
        nombre: "no use delay",
        descripcion: "reduces repeat use delay for food and drinks.",
        categoria: Categoria::Player,
    },
    Modulo {
        id: "ping_fix",
        nombre: "ping fix",
        descripcion: "shows the latest latency from the player list.",
        categoria: Categoria::Utility,
    },
    Modulo {
        id: "refill",
        nombre: "refill",
        descripcion: "swap partial stacks for larger ones in your open local inventory.",
        categoria: Categoria::Player,
    },
    Modulo {
        id: "teams",
        nombre: "teams",
        descripcion: "ignore teammates when selecting a weapon and aiming.",
        categoria: Categoria::Utility,
    },
    Modulo {
        id: "timer",
        nombre: "timer",
        descripcion:
            "adjust the client clock in a private single-player world. server ticks stay unchanged.",
        categoria: Categoria::Utility,
    },
    Modulo {
        id: "jump_reset",
        nombre: "jump reset",
        descripcion: "jumps when hit on the ground. leaves knockback velocity unchanged.",
        categoria: Categoria::Move,
    },
    Modulo {
        id: "fullbright",
        nombre: "fullbright",
        descripcion: "brighten the world. restores your brightness when disabled.",
        categoria: Categoria::Visual,
    },
];

/// Muestra primero Aim Assist para permitir editar sus ajustes aunque la
/// conexión al juego esté pendiente. Después van los módulos disponibles.
pub fn indices_de(categoria: Categoria) -> Vec<usize> {
    let mut indices: Vec<_> = MODULOS
        .iter()
        .enumerate()
        .filter(|(_, m)| m.categoria == categoria)
        .map(|(i, _)| i)
        .collect();
    indices.sort_by_key(|&i| {
        if MODULOS[i].id == "aim_assist" {
            0
        } else if MODULOS[i].disponible() {
            1
        } else if MODULOS[i].requiere_puente() {
            2
        } else {
            3
        }
    });
    indices
}

/// Busca un módulo por su identificador de Slinky.
pub fn indice_por_id(id: &str) -> Option<usize> {
    MODULOS.iter().position(|m| m.id == id)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn el_registro_conserva_indices_y_anade_fullbright() {
        assert_eq!(MODULOS.len(), 69);
        assert_eq!(indice_por_id("jump_reset"), Some(67));
        assert_eq!(indice_por_id("fullbright"), Some(68));
        for (i, &id) in EXTENSIONES.iter().enumerate() {
            assert_eq!(extension(id), 1 << i);
            assert!(indice_por_id(id).is_some());
        }
        assert_eq!(indices_de(Categoria::Combat).len(), 17);
        assert_eq!(indices_de(Categoria::Visual).len(), 16);
        assert_eq!(indices_de(Categoria::Move).len(), 11);
        assert_eq!(indices_de(Categoria::Block).len(), 7);
        assert_eq!(indices_de(Categoria::Utility).len(), 9);
        assert_eq!(indices_de(Categoria::Player).len(), 9);
    }

    #[test]
    fn identificadores_y_nombres_son_unicos() {
        let mut ids = HashSet::new();
        let mut nombres = HashSet::new();
        for m in &MODULOS {
            assert!(ids.insert(m.id), "id duplicado: {}", m.id);
            assert!(nombres.insert(m.nombre), "nombre duplicado: {}", m.nombre);
            assert!(!m.descripcion.is_empty());
            assert_ne!(m.categoria, Categoria::Hud);
        }
        assert_eq!(indice_por_id("aim_assist"), Some(0));
        assert!(indice_por_id("jump_reset").is_some());
        assert_eq!(
            indice_por_id("auto_clicker").map(|i| MODULOS[i].nombre),
            Some("auto clicker")
        );
        assert_eq!(indice_por_id("no_existe"), None);
    }
}
