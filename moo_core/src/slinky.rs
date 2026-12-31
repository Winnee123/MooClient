//! Puertos de la lógica de juego de Slinky a Rust.
//!
//! Cada módulo replica el algoritmo de su homólogo en
//! `respaldo/version-descartada-20261230/moo_forge/src/moo/` de forma que,
//! dado el estado del juego, produce las mismas acciones de control y
//! renderizado. Los tipos de `estado` son el mínimo necesario para que el
//! código sea autocontenido y se pueda probar sin las clases de Minecraft.

pub mod combat;
pub mod conexion;
pub mod free_look;
pub mod jump_reset;
pub mod movement;
pub mod player_mods;
pub mod use_items;
pub mod visuals;

/// Estado mínimo del juego que consumen los módulos portados de Slinky.
#[derive(Clone, Debug, Default)]
pub struct Mundo {
    pub the_player: Option<Jugador>,
    pub the_world: Option<MundoEstado>,
    pub object_mouse_over: Option<Golpe>,
    pub game_settings: Ajustes,
    pub player_controller: Option<ControlJugador>,
    pub current_screen: Pantalla,
    pub in_game_has_focus: bool,
    pub is_game_paused: bool,
    pub hide_gui: bool,
    pub is_singleplayer: bool,
    pub render_view_es_jugador: bool,
    pub net_handler: Option<ManejadorRed>,
    pub display_activo: bool,
    pub movement_input: MovimientoInput,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Pantalla {
    #[default]
    Ninguna,
    Inventario,
    Cofre,
}

#[derive(Clone, Debug, Default)]
pub struct Jugador {
    pub pos_x: f64,
    pub pos_y: f64,
    pub pos_z: f64,
    pub last_tick_pos_x: f64,
    pub last_tick_pos_y: f64,
    pub last_tick_pos_z: f64,
    pub motion_x: f64,
    pub motion_y: f64,
    pub motion_z: f64,
    pub rotation_yaw: f64,
    pub rotation_pitch: f64,
    pub height: f64,
    pub on_ground: bool,
    pub is_sprinting: bool,
    pub is_sneaking: bool,
    pub is_using_item: bool,
    pub is_riding: bool,
    pub is_collided_horizontally: bool,
    pub capabilities_flying: bool,
    pub capabilities_allow_flying: bool,
    pub capabilities_allow_edit: bool,
    pub is_spectator: bool,
    pub is_entity_alive: bool,
    pub entidad_viva: bool,
    pub espectador: bool,
    pub invisible_al_jugador: bool,
    pub is_player_sleeping: bool,
    pub is_in_water: bool,
    pub is_in_lava: bool,
    pub is_on_ladder: bool,
    pub fall_distance: f64,
    pub hurt_time: i32,
    pub time_in_portal: f64,
    pub prev_time_in_portal: f64,
    pub fish_entity: bool,
    pub inventory: Inventario,
    pub open_container_es_inventory: bool,
    pub item_stack_nulo: bool,
    pub eye_height: f64,
    pub comida_nivel: i32,
    pub vida: f64,
    pub vida_maxima: f64,
    pub uid: String,
    pub nombre: String,
    pub ticks_existidos: i32,
    pub no_clip: bool,
}

#[derive(Clone, Debug)]
pub struct Inventario {
    pub current_item: i32,
    pub main: [Option<Pila>; 36],
}

impl Default for Inventario {
    fn default() -> Self {
        Self {
            current_item: 0,
            main: [None; 36],
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pila {
    pub item_tipo: &'static str,
    pub stack_size: i32,
    pub max_stack_size: i32,
    pub metadata: i32,
}

#[derive(Clone, Debug, Default)]
pub struct MundoEstado {
    pub player_entities: Vec<Jugador>,
    pub loaded_entity_list: Vec<Entidad>,
    pub loaded_tile_entity_list: Vec<EntidadBaldosa>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Entidad {
    pub pos_x: f64,
    pub pos_y: f64,
    pub pos_z: f64,
    pub last_tick_pos_x: f64,
    pub last_tick_pos_y: f64,
    pub last_tick_pos_z: f64,
    pub motion_x: f64,
    pub motion_y: f64,
    pub motion_z: f64,
    pub height: f64,
    pub nombre: String,
    pub uid: String,
    pub muerto: bool,
    pub invisible: bool,
    pub invisible_al_jugador: bool,
    pub espectador: bool,
    pub entidad_viva: bool,
    pub es_item: bool,
    pub es_proyectil: bool,
    pub es_sneaking: bool,
    pub bounding_box: (f64, f64, f64, f64, f64, f64),
    pub hurt_time: i32,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct EntidadBaldosa {
    pub x: i32,
    pub y: i32,
    pub z: i32,
    pub invalida: bool,
    pub es_cofre: bool,
    pub es_cofre_ender: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Golpe {
    pub tipo_bloque: bool,
    pub entidad_hit: bool,
    pub block_x: i32,
    pub block_y: i32,
    pub block_z: i32,
    pub hit_vec: (f64, f64, f64),
    pub lado: i32,
}

#[derive(Clone, Debug, Default)]
pub struct Ajustes {
    pub key_bind_attack_abajo: bool,
    pub key_bind_use_item_abajo: bool,
    pub key_bind_jump_abajo: bool,
    pub key_bind_forward_abajo: bool,
    pub key_bind_back_abajo: bool,
    pub key_bind_left_abajo: bool,
    pub key_bind_right_abajo: bool,
    pub key_bind_sneak_abajo: bool,
    pub key_bind_sprint_abajo: bool,
    pub key_bind_drop_abajo: bool,
    pub mouse_sensibilidad: f32,
    pub invert_mouse: bool,
    pub tercer_view: i32,
    pub debug_cam: bool,
    pub smooth_camera: bool,
    pub anaglyph: bool,
    pub hide_gui: bool,
}

#[derive(Clone, Debug, Default)]
pub struct ControlJugador {
    pub golpeando_bloque: bool,
}

#[derive(Clone, Debug, Default)]
pub struct ManejadorRed {
    pub info_jugador: Option<InfoJugador>,
}

#[derive(Clone, Debug, Default)]
pub struct InfoJugador {
    pub tiempo_respuesta: i32,
}

#[derive(Clone, Debug, Default)]
pub struct Bloque {
    pub nombre: &'static str,
    pub material: Material,
    pub requiere_herramienta: bool,
    pub resbaladizo: f32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Material {
    #[default]
    Aire,
    Agua,
    Tierra,
}

impl Bloque {
    pub fn slipperiness(&self) -> f32 {
        self.resbaladizo
    }
}

/// Resultado de un tick de un módulo de control: qué teclas/botones anular.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Controles {
    pub ataque: bool,
    pub usar_objeto: bool,
    pub saltar: bool,
    pub agacharse: bool,
    pub sprintar: bool,
    pub adelante: bool,
    pub atras: bool,
    pub izquierda: bool,
    pub derecha: bool,
    pub cambiar_ranura: Option<i32>,
}

/// Resultado de renderizado visual: qué elementos dibujar.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum DibujoVisual {
    #[default]
    Nada,
    EspJugador {
        nombre: String,
        x: f64,
        y: f64,
        z: f64,
    },
    EspItem {
        x: f64,
        y: f64,
        z: f64,
    },
    CajaBloque {
        min_x: f64,
        min_y: f64,
        min_z: f64,
        max_x: f64,
        max_y: f64,
        max_z: f64,
    },
    CajaCofre {
        min_x: f64,
        min_y: f64,
        min_z: f64,
        max_x: f64,
        max_y: f64,
        max_z: f64,
    },
    Trayectoria {
        puntos: Vec<(f64, f64, f64)>,
    },
    Puntero {
        angulo: f64,
    },
    Indicador {
        angulo: f64,
    },
}

/// Caja de alineación de ejes (EAA).
#[derive(Clone, Copy, Debug, Default)]
pub struct AxisAlignedBB {
    pub min_x: f64,
    pub min_y: f64,
    pub min_z: f64,
    pub max_x: f64,
    pub max_y: f64,
    pub max_z: f64,
}

/// Estado compartido entre el panel y los módulos (lo que Slinky leía del JSON).
#[derive(Clone, Debug, Default)]
pub struct EstadoSlinky {
    pub modulos_activos: std::collections::HashSet<String>,
    pub cps: u32,
    pub rgb: u32,
    pub menu_abierto: bool,
}

/// Movimiento del ratón e input.
#[derive(Clone, Debug, Default)]
pub struct MovimientoInput {
    pub move_forward: f64,
    pub move_strafe: f64,
    pub jump: bool,
    pub sneak: bool,
}
