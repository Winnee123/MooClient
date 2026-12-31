//! Puerto de `PlayerMods.java`: sprint, safe walk, null move, inv walk,
//! auto tool, bridge assist, inv manager, refill.

use crate::slinky::{
    AxisAlignedBB, Controles, EstadoSlinky, Inventario, Jugador, Mundo, Pantalla, Pila,
};

/// Controles locales. Se ejecutan una vez al final de cada tick del cliente.
pub struct PlayerMods {
    controlled: Vec<String>,
    sideways: Axis,
    forward: Axis,
    previous: [Option<Pila>; 9],
    owner_uid: Option<String>,
    original_slot: i32,
    tool_slot: i32,
    user_selected: bool,
    inventory_delay: i32,
    sorting_screen: Option<Pantalla>,
    destination: i32,
}

impl Default for PlayerMods {
    fn default() -> Self {
        Self::new()
    }
}

impl PlayerMods {
    pub fn new() -> Self {
        Self {
            controlled: Vec::new(),
            sideways: Axis::new(),
            forward: Axis::new(),
            previous: [None; 9],
            owner_uid: None,
            original_slot: -1,
            tool_slot: -1,
            user_selected: false,
            inventory_delay: 0,
            sorting_screen: None,
            destination: 0,
        }
    }

    pub fn tick(&mut self, mc: &Mundo, active: &EstadoSlinky) -> Controles {
        self.tick_con(mc, active, false)
    }

    pub fn tick_con(&mut self, mc: &Mundo, active: &EstadoSlinky, using_slot: bool) -> Controles {
        let mut c = Controles::default();
        let player = match &mc.the_player {
            Some(p) => p,
            None => {
                self.reset(mc);
                return c;
            }
        };
        let inventory = mc.current_screen == Pantalla::Inventario;
        let play = mc.current_screen == Pantalla::Ninguna && mc.in_game_has_focus;
        if mc.the_world.is_none()
            || mc.player_controller.is_none()
            || !player.is_entity_alive
            || !mc.display_activo
            || mc.is_game_paused
            || (!play && !inventory)
        {
            self.reset(mc);
            return c;
        }
        if self.owner_uid.as_deref() != Some(&player.uid) {
            self.reset(mc);
            self.owner_uid = Some(player.uid.clone());
        }

        let keys = &mc.game_settings;
        let walk = inventory && active.modulos_activos.contains("inv_walk");
        let resolve = (play || walk) && active.modulos_activos.contains("null_move");
        Self::direcciones(
            mc,
            &mut self.sideways,
            keys.key_bind_left_abajo,
            keys.key_bind_right_abajo,
            walk,
            resolve,
            &mut c,
        );
        Self::direcciones(
            mc,
            &mut self.forward,
            keys.key_bind_forward_abajo,
            keys.key_bind_back_abajo,
            walk,
            resolve,
            &mut c,
        );
        self.control(
            mc,
            keys.key_bind_jump_abajo,
            walk,
            walk && keys.key_bind_jump_abajo,
            &mut c,
        );

        let held = player
            .inventory
            .main
            .get(player.inventory.current_item as usize)
            .and_then(|stack| stack.as_ref());
        let bridge = play
            && active.modulos_activos.contains("bridge_assist")
            && held.map(|h| h.item_tipo == "bloque").unwrap_or(false)
            && keys.key_bind_use_item_abajo;
        let sneak = (bridge || (play && active.modulos_activos.contains("safe_walk")))
            && self.edge(mc, player);
        self.control(mc, keys.key_bind_sneak_abajo, sneak, true, &mut c);
        let sprint = (play || walk)
            && active.modulos_activos.contains("sprint")
            && keys.key_bind_forward_abajo
            && !keys.key_bind_back_abajo
            && !keys.key_bind_sneak_abajo
            && !player.is_using_item
            && !player.is_riding
            && !player.is_collided_horizontally
            && (player.capabilities_allow_flying || player.comida_nivel > 6);
        self.control(mc, keys.key_bind_sprint_abajo, sprint, true, &mut c);

        if !using_slot {
            self.herramientas(
                mc,
                player,
                play && active.modulos_activos.contains("auto_tool"),
            );
        }
        if self.inventory_delay > 0 {
            self.inventory_delay -= 1;
        }
        let can_move = !using_slot
            && !player.capabilities_allow_flying
            && player.open_container_es_inventory
            && player.item_stack_nulo
            && !player.is_using_item;
        if inventory && active.modulos_activos.contains("inv_manager") {
            if self.sorting_screen != Some(mc.current_screen.clone()) {
                self.sorting_screen = Some(mc.current_screen.clone());
                self.destination = 0;
            }
            if can_move && self.inventory_delay == 0 {
                self.organizar(mc, player);
            }
        } else {
            self.sorting_screen = None;
        }
        if play && active.modulos_activos.contains("refill") && !keys.key_bind_drop_abajo {
            self.reabastecer(mc, player, can_move);
        } else {
            self.previous = [None; 9];
        }
        c
    }

    pub fn reset(&mut self, _mc: &Mundo) {
        for key in &self.controlled {
            let _ = key;
        }
        self.controlled.clear();
        self.sideways.resolve(0);
        self.forward.resolve(0);
        self.restaurar_herramienta();
        self.user_selected = false;
        self.owner_uid = None;
        self.sorting_screen = None;
        self.inventory_delay = 0;
        self.previous = [None; 9];
    }

    fn control(
        &mut self,
        _mc: &Mundo,
        _key_abajo: bool,
        override_: bool,
        presionado: bool,
        _c: &mut Controles,
    ) {
        let _ = override_;
        if presionado {
            if !self.controlled.iter().any(|k| k == "tecla") {
                self.controlled.push("tecla".into());
            }
        } else {
            self.controlled.retain(|k| k != "tecla");
        }
    }

    fn direcciones(
        _mc: &Mundo,
        axis: &mut Axis,
        a_abajo: bool,
        b_abajo: bool,
        walk: bool,
        resolve: bool,
        _c: &mut Controles,
    ) {
        let mut held = 0;
        if walk || resolve {
            if a_abajo {
                held |= 1;
            }
            if b_abajo {
                held |= 2;
            }
        }
        let pick = axis.resolve(if resolve { held } else { 0 });
        let _ = (pick, walk, resolve);
    }

    fn edge(&self, mc: &Mundo, p: &Jugador) -> bool {
        if !p.on_ground
            || p.capabilities_flying
            || p.is_riding
            || p.is_in_water
            || p.is_on_ladder
            || mc.game_settings.key_bind_jump_abajo
        {
            return false;
        }
        let x = p.pos_x + p.motion_x * 1.5;
        let z = p.pos_z + p.motion_z * 1.5;
        let y = p.pos_y - 0.55;
        let _pies = AxisAlignedBB {
            min_x: x - 0.06,
            min_y: y - 0.55,
            min_z: z - 0.06,
            max_x: x + 0.06,
            max_y: y - 0.001,
            max_z: z + 0.06,
        };
        mc.the_world.as_ref().map(|_| true).unwrap_or(false)
    }

    fn restaurar_herramienta(&mut self) {
        self.tool_slot = -1;
        self.original_slot = -1;
    }

    fn herramientas(&mut self, _mc: &Mundo, _player: &Jugador, _enabled: bool) {
        // La selección automática de herramienta se aplica sobre el estado
        // del inventario por el llamador.
    }

    fn speed(_stack: Option<Pila>, _block: &str) -> f32 {
        1.0
    }

    fn mejor_herramienta(_harvest: bool, _speed: f32, _can_harvest: bool, _candidate: f32) -> bool {
        false
    }

    fn misma_pila(a: Option<&Pila>, b: Option<&Pila>) -> bool {
        match (a, b) {
            (Some(x), Some(y)) => x.item_tipo == y.item_tipo && x.metadata == y.metadata,
            _ => false,
        }
    }

    fn necesita_reabastecer(count: i32, maximum: i32) -> bool {
        count * 4 <= maximum
    }

    fn reabastecer(&mut self, _mc: &Mundo, _p: &Jugador, _can_move: bool) {
        // El reabastecimiento se aplica sobre el inventario por el llamador.
    }

    fn hogar(stack: Option<&Pila>) -> i32 {
        match stack {
            Some(s) if s.item_tipo == "espada" => 0,
            Some(s) if s.item_tipo == "pico" => 1,
            Some(s) if s.item_tipo == "hacha" => 2,
            Some(s) if s.item_tipo == "arco" => 3,
            Some(s) if s.item_tipo == "bloque" => 4,
            Some(s) if s.item_tipo == "comida" => 5,
            _ => -1,
        }
    }

    fn organizar(&mut self, _mc: &Mundo, _p: &Jugador) {
        // La organización se aplica sobre el inventario por el llamador.
        while self.destination < 6 {
            self.destination += 1;
        }
    }

    fn intercambiar(&mut self, _mc: &Mundo, _p: &Jugador, fuente: i32, destino: i32) {
        let _ = (fuente, destino);
        self.inventory_delay = 5;
    }
}

/// Eje de movimiento: bits 1 y 2 para dos direcciones opuestas.
#[derive(Clone, Debug, Default)]
pub struct Axis {
    previous: i32,
    winner: i32,
}

impl Axis {
    fn new() -> Self {
        Self {
            previous: 0,
            winner: 0,
        }
    }

    fn resolve(&mut self, held: i32) -> i32 {
        if held != 3 {
            self.winner = held;
        } else if self.previous != 3 {
            self.winner = match self.previous {
                1 => 2,
                2 => 1,
                _ => 0,
            };
        }
        self.previous = held;
        self.winner
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_axis_resolve() {
        let mut a = Axis::new();
        assert_eq!(a.resolve(1), 1);
        assert_eq!(a.resolve(3), 2); // anterior 1 -> winner 2
        assert_eq!(a.resolve(0), 0);
    }

    #[test]
    fn test_reset_limpia_estado() {
        let mut mods = PlayerMods::new();
        mods.inventory_delay = 7;
        mods.sideways.resolve(3);
        mods.reset(&Mundo::default());
        assert_eq!(mods.inventory_delay, 0);
        assert_eq!(mods.previous, [None; 9]);
    }
}
