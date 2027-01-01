//! Catálogo de referencia. Aim Assist y Jump Reset requieren un puente activo.
//!
//! Los nombres, descripciones y categorías se extrajeron de `libslinky.dll`
//! y se mantienen los identificadores de las configuraciones anteriores.

use crate::bridge::Features;
use std::cell::Cell;

thread_local! {
    static PUENTE_LISTO: Cell<Option<Features>> = const { Cell::new(None) };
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
}

impl Modulo {
    pub fn motor(&self) -> Motor {
        match self.id {
            // HUD / utilidades del panel (ya estaban disponibles).
            "gui" | "mod_overlay" | "notifications" | "debug" | "auto_clicker" => Motor::Local,
            // Combat — implementado en Slinky (Combat.java).
            "auto_block" | "auto_weapon" | "criticals" | "hit_select" | "sprint_reset" => {
                Motor::Local
            }
            // Move — implementado en Slinky (Movement.java / Combat.java).
            "fast_accel" | "instant_stop" | "inv_walk" | "keep_sprint" | "no_slow"
            | "null_move" | "safe_walk" | "strafe" => Motor::Local,
            // Block — implementado en Slinky (Building.java / UseItems.java).
            "auto_tool" | "block_in" | "bridge_assist" | "clutch" | "fast_place" | "fast_mine" => {
                Motor::Local
            }
            // Player — implementado en Slinky (PlayerMods.java / UseItems.java).
            "auto_pot" | "auto_rod" | "auto_soup" | "inv_manager" | "refill" => Motor::Local,
            // Others — implementado en Slinky (Combat.java / UseItems.java).
            "anti_bot" | "chest_stealer" | "friends" | "ping_fix" | "teams" => Motor::Local,
            // Visuals — implementado en Slinky (Visuals.java / FreeLook.java / CameraEffects.java).
            "anti_debuff" | "block_esp" | "chest_esp" | "free_look" | "indicators" | "item_esp"
            | "name_tags" | "no_hurt_cam" | "player_esp" | "pointers" | "trajectories" => {
                Motor::Local
            }
            // Estos módulos requieren datos y cambios en el ciclo de Minecraft.
            "aim_assist" | "jump_reset" | "no_hit_delay" | "sprint" | "no_jump_delay" => {
                Motor::Pendiente
            }
            // Pendiente: no hay implementación conectada al juego.
            _ => Motor::Pendiente,
        }
    }

    pub fn requiere_puente(&self) -> bool {
        matches!(
            self.id,
            "aim_assist" | "jump_reset" | "sprint" | "no_jump_delay"
        )
    }

    pub fn disponible(&self) -> bool {
        match self.id {
            "sprint" => PUENTE_LISTO.with(|estado| estado.get().is_some_and(|f| f.sprint)),
            "no_jump_delay" => {
                PUENTE_LISTO.with(|estado| estado.get().is_some_and(|f| f.no_jump_delay))
            }
            "aim_assist" | "jump_reset" => PUENTE_LISTO.with(|estado| estado.get().is_some()),
            _ => self.motor() == Motor::Local,
        }
    }

    pub fn estado_puente(&self) -> &'static str {
        match PUENTE_LISTO.with(Cell::get) {
            None => "bridge off",
            Some(f) if !f.silent => "update",
            Some(_) => "unavailable",
        }
    }
}

/// Los 67 identificadores originales más Jump Reset, propio de MooClient.
pub static MODULOS: [Modulo; 68] = [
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
        descripcion: "clicks for you when holding down left-click.",
        categoria: Categoria::Combat,
    },
    Modulo {
        id: "auto_weapon",
        nombre: "auto weapon",
        descripcion: "selects your weapon when aiming on players.",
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
        descripcion: "configure which items are considered weapons.",
        categoria: Categoria::Combat,
    },
    // Visual (15)
    Modulo {
        id: "anti_debuff",
        nombre: "anti debuff",
        descripcion: "removes negative visual effects.",
        categoria: Categoria::Visual,
    },
    Modulo {
        id: "block_esp",
        nombre: "block esp",
        descripcion: "highlights blocks.",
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
        descripcion: "highlights chests.",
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
        nombre: "gui",
        descripcion: "graphical interface for the cheat.",
        categoria: Categoria::Visual,
    },
    Modulo {
        id: "indicators",
        nombre: "indicators",
        descripcion: "points to incoming projectiles.",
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
        descripcion: "makes player name tags easier to see.",
        categoria: Categoria::Visual,
    },
    Modulo {
        id: "no_hurt_cam",
        nombre: "no hurt cam",
        descripcion: "removes camera shake when taking damage.",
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
        descripcion: "highlights other players.",
        categoria: Categoria::Visual,
    },
    Modulo {
        id: "pointers",
        nombre: "pointers",
        descripcion: "points to other players.",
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
        descripcion: "increases block mining speed.",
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
        descripcion: "ignores npcs for specific modules.",
        categoria: Categoria::Utility,
    },
    Modulo {
        id: "auto_pot",
        nombre: "auto pot",
        descripcion: "uses healing potions for you.",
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
        descripcion: "uses soups for you.",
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
        descripcion: "automatically loots chests for you.",
        categoria: Categoria::Utility,
    },
    Modulo {
        id: "debug",
        nombre: "debug",
        descripcion: "prints debug information in chat.",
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
        descripcion: "lets you mark other players as friendly.",
        categoria: Categoria::Utility,
    },
    Modulo {
        id: "inv_manager",
        nombre: "inv manager",
        descripcion: "organises your inventory for you.",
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
        descripcion: "removes vanilla delay when consuming items.",
        categoria: Categoria::Player,
    },
    Modulo {
        id: "ping_fix",
        nombre: "ping fix",
        descripcion: "shows your real ping while using lag mods.",
        categoria: Categoria::Utility,
    },
    Modulo {
        id: "refill",
        nombre: "refill",
        descripcion: "automatically moves items into your hotbar.",
        categoria: Categoria::Player,
    },
    Modulo {
        id: "teams",
        nombre: "teams",
        descripcion: "ignores teammates for specific modules.",
        categoria: Categoria::Utility,
    },
    Modulo {
        id: "timer",
        nombre: "timer",
        descripcion: "modifies the speed the game runs at.",
        categoria: Categoria::Utility,
    },
    Modulo {
        id: "jump_reset",
        nombre: "jump reset",
        descripcion: "jumps on damage detected while grounded; does not change knockback velocity.",
        categoria: Categoria::Move,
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
        } else {
            2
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
    fn el_registro_conserva_los_67_modulos_y_anade_jump_reset() {
        assert_eq!(MODULOS.len(), 68);
        assert_eq!(indices_de(Categoria::Combat).len(), 17);
        assert_eq!(indices_de(Categoria::Visual).len(), 15);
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
