//! ABI C y puente JNI para que el adaptador Forge entregue snapshots reales a
//! los motores de MooClient.
//!
//! Esta DLL NO descubre la JVM ni inspecciona memoria del proceso. El host
//! obtiene los datos en el ciclo de juego y llama a los métodos JNI o a
//! `moo_runtime_tick`. Los punteros C sólo son válidos durante cada llamada.

use moo_core::aim_assist::{AimAssist, Fotograma, JugadorVista, Objetivo, SalidaAim};
use moo_core::config::{Config, ModoAim};
use moo_core::jump_reset::JumpReset;
use std::panic::{catch_unwind, AssertUnwindSafe};

mod jni_bridge;

const MAX_TARGETS: usize = 4096;

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct MooTarget {
    pub id: u64,
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub height: f64,
    pub eligible: u8,
    pub visible: u8,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct MooFrame {
    pub now_ms: u64,
    pub enabled: u8,
    pub focused: u8,
    pub menu_open: u8,
    pub attacking: u8,
    pub using_item: u8,
    pub mining: u8,
    pub player_x: f64,
    pub player_y: f64,
    pub player_z: f64,
    pub eye_height: f64,
    pub yaw: f64,
    pub pitch: f64,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct MooOutput {
    /// 0 = sin salida, 1 = rotación de cámara, 2 = rotación para servidor.
    pub kind: u32,
    /// Identificador opaco suministrado por el host en MooTarget.id.
    pub target_id: u64,
    pub yaw: f64,
    pub pitch: f64,
}

#[derive(Default)]
pub struct MooRuntime {
    aim: AimAssist,
    jump: JumpReset,
    config: Config,
}

#[no_mangle]
pub extern "C" fn moo_abi_version() -> u32 {
    1
}

#[no_mangle]
pub extern "C" fn moo_runtime_create() -> *mut MooRuntime {
    Box::into_raw(Box::new(MooRuntime::default()))
}

#[no_mangle]
pub unsafe extern "C" fn moo_runtime_destroy(runtime: *mut MooRuntime) {
    if !runtime.is_null() {
        drop(Box::from_raw(runtime));
    }
}

/// mode: 0=Normal, 1=Silent, 2=Human.
/// Las velocidades se expresan en décimas de grado por tick.
#[no_mangle]
pub unsafe extern "C" fn moo_runtime_configure(
    runtime: *mut MooRuntime,
    mode: u32,
    fov_degrees: u32,
    range_tenths: u32,
    yaw_speed_tenths: u32,
    pitch_speed_tenths: u32,
    reaction_ms: u32,
    variation_percent: u32,
) -> i32 {
    let Some(runtime) = runtime.as_mut() else {
        return -1;
    };
    let mode = match mode {
        0 => ModoAim::Normal,
        1 => ModoAim::Silent,
        2 => ModoAim::Human,
        _ => return -2,
    };
    let mode_changed = runtime.config.aim_modo != mode;
    runtime.config.aim_modo = mode;
    let settings = runtime.config.ajustes_aim_mut(mode);
    let previous = *settings;
    settings.fov_grados = fov_degrees;
    settings.alcance_decimas = range_tenths;
    settings.yaw_decimas = yaw_speed_tenths;
    settings.pitch_decimas = pitch_speed_tenths;
    settings.reaccion_ms = reaction_ms;
    settings.variacion_pct = variation_percent;
    settings.limitar();
    if mode_changed || previous != *settings {
        runtime.aim.reiniciar();
    }
    0
}

/// Procesa un snapshot. Retorna 0 si no hay salida, 1 para cámara o 2 para
/// servidor. El host es responsable de aplicar la salida en el contexto
/// correcto del juego; este crate no modifica objetos Minecraft.
#[no_mangle]
pub unsafe extern "C" fn moo_runtime_tick(
    runtime: *mut MooRuntime,
    frame: *const MooFrame,
    targets: *const MooTarget,
    target_count: usize,
    output: *mut MooOutput,
) -> i32 {
    if runtime.is_null() || frame.is_null() || output.is_null() {
        return -1;
    }
    if target_count > MAX_TARGETS || (target_count > 0 && targets.is_null()) {
        return -2;
    }
    let result = catch_unwind(AssertUnwindSafe(|| {
        let runtime = &mut *runtime;
        let frame = *frame;
        let raw_targets = if target_count == 0 {
            &[][..]
        } else {
            std::slice::from_raw_parts(targets, target_count)
        };
        let ids: Vec<String> = raw_targets.iter().map(|t| t.id.to_string()).collect();
        let converted: Vec<Objetivo<'_>> = raw_targets
            .iter()
            .zip(ids.iter())
            .map(|(t, id)| Objetivo {
                id,
                x: t.x,
                y: t.y,
                z: t.z,
                altura: t.height,
                elegible: t.eligible != 0,
                visible: t.visible != 0,
            })
            .collect();
        let player = JugadorVista {
            x: frame.player_x,
            y: frame.player_y,
            z: frame.player_z,
            altura_ojos: frame.eye_height,
            yaw: frame.yaw,
            pitch: frame.pitch,
        };
        let snapshot = Fotograma {
            ahora_ms: frame.now_ms,
            habilitado: frame.enabled != 0,
            jugador: player,
            objetivos: &converted,
            en_foco: frame.focused != 0,
            menu_abierto: frame.menu_open != 0,
            atacando: frame.attacking != 0,
            usando_item: frame.using_item != 0,
            minando: frame.mining != 0,
        };
        let mut out = MooOutput::default();
        if let Some(value) = runtime.aim.avanzar(&runtime.config, snapshot) {
            match value {
                SalidaAim::Camara {
                    objetivo,
                    delta_yaw,
                    delta_pitch,
                } => {
                    out.kind = 1;
                    out.target_id = objetivo.parse().unwrap_or(0);
                    out.yaw = delta_yaw;
                    out.pitch = delta_pitch;
                }
                SalidaAim::Servidor {
                    objetivo,
                    yaw,
                    pitch,
                } => {
                    out.kind = 2;
                    out.target_id = objetivo.parse().unwrap_or(0);
                    out.yaw = yaw;
                    out.pitch = pitch;
                }
            }
        }
        *output = out;
        out.kind as i32
    }));
    result.unwrap_or(-3)
}

/// Reinicia la adquisición/reacción del motor.
#[no_mangle]
pub unsafe extern "C" fn moo_runtime_reset(runtime: *mut MooRuntime) -> i32 {
    let Some(runtime) = runtime.as_mut() else {
        return -1;
    };
    runtime.aim.reiniciar();
    0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn expone_version_abi_y_contexto_creable() {
        assert_eq!(moo_abi_version(), 1);
        let runtime = moo_runtime_create();
        assert!(!runtime.is_null());
        unsafe { moo_runtime_destroy(runtime) };
    }

    #[test]
    fn valida_modo_y_rechaza_contexto_nulo() {
        let runtime = moo_runtime_create();
        unsafe {
            assert_eq!(moo_runtime_configure(runtime, 99, 90, 40, 30, 30, 0, 0), -2);
            assert_eq!(moo_runtime_configure(runtime, 0, 90, 40, 30, 30, 0, 0), 0);
            assert_eq!(
                moo_runtime_configure(std::ptr::null_mut(), 0, 90, 40, 30, 30, 0, 0),
                -1
            );
            moo_runtime_destroy(runtime);
        }
    }

    #[test]
    fn tick_sin_objetivos_devuelve_salida_vacia() {
        let runtime = moo_runtime_create();
        let frame = MooFrame {
            now_ms: 1,
            enabled: 1,
            focused: 1,
            attacking: 1,
            eye_height: 1.62,
            ..MooFrame::default()
        };
        let mut output = MooOutput {
            kind: 99,
            target_id: 99,
            yaw: 99.0,
            pitch: 99.0,
        };

        let result = unsafe { moo_runtime_tick(runtime, &frame, std::ptr::null(), 0, &mut output) };

        assert_eq!(result, 0);
        assert_eq!(output.kind, 0);
        assert_eq!(output.target_id, 0);
        assert_eq!(output.yaw, 0.0);
        assert_eq!(output.pitch, 0.0);
        unsafe { moo_runtime_destroy(runtime) };
    }

    #[test]
    fn tick_rechaza_argumentos_invalidos() {
        let runtime = moo_runtime_create();
        let frame = MooFrame::default();
        let mut output = MooOutput::default();

        unsafe {
            assert_eq!(
                moo_runtime_tick(runtime, std::ptr::null(), std::ptr::null(), 0, &mut output),
                -1
            );
            assert_eq!(
                moo_runtime_tick(runtime, &frame, std::ptr::null(), 1, &mut output),
                -2
            );
            assert_eq!(
                moo_runtime_tick(
                    runtime,
                    &frame,
                    std::ptr::null(),
                    MAX_TARGETS + 1,
                    &mut output
                ),
                -2
            );
            moo_runtime_destroy(runtime);
        }
    }

    #[test]
    fn tick_normal_devuelve_delta_y_conserva_id_del_objetivo() {
        let runtime = moo_runtime_create();
        let frame = MooFrame {
            now_ms: 10,
            enabled: 1,
            focused: 1,
            attacking: 1,
            eye_height: 1.62,
            ..MooFrame::default()
        };
        let target = MooTarget {
            id: 42,
            x: 0.0,
            y: 0.0,
            z: 3.0,
            height: 1.8,
            eligible: 1,
            visible: 1,
        };
        let mut output = MooOutput::default();
        unsafe {
            assert_eq!(moo_runtime_configure(runtime, 0, 90, 60, 30, 30, 0, 0), 0);
            assert_eq!(
                moo_runtime_tick(runtime, &frame, &target, 1, &mut output),
                1
            );
            assert_eq!(output.kind, 1);
            assert_eq!(output.target_id, 42);
            assert!(output.yaw.is_finite());
            assert!(output.pitch.is_finite());
            moo_runtime_destroy(runtime);
        }
    }

    #[test]
    fn tick_silent_devuelve_rotacion_absoluta_sin_confundirla_con_delta() {
        let runtime = moo_runtime_create();
        let frame = MooFrame {
            now_ms: 10,
            enabled: 1,
            focused: 1,
            attacking: 1,
            eye_height: 1.62,
            yaw: 25.0,
            pitch: -4.0,
            ..MooFrame::default()
        };
        let target = MooTarget {
            id: 77,
            x: 0.0,
            y: 0.0,
            z: 3.0,
            height: 1.8,
            eligible: 1,
            visible: 1,
        };
        let mut output = MooOutput::default();
        unsafe {
            assert_eq!(moo_runtime_configure(runtime, 1, 90, 60, 30, 30, 0, 0), 0);
            assert_eq!(
                moo_runtime_tick(runtime, &frame, &target, 1, &mut output),
                2
            );
            assert_eq!(output.kind, 2);
            assert_eq!(output.target_id, 77);
            assert!(output.yaw.abs() < 1.0);
            assert!(output.pitch.is_finite());
            moo_runtime_destroy(runtime);
        }
    }

    #[test]
    fn configurar_valores_identicos_no_reinicia_reaccion_human() {
        let runtime = moo_runtime_create();
        let mut frame = MooFrame {
            enabled: 1,
            focused: 1,
            attacking: 1,
            eye_height: 1.62,
            ..MooFrame::default()
        };
        let target = MooTarget {
            id: 17,
            x: 1.0,
            z: 3.0,
            height: 1.8,
            eligible: 1,
            visible: 1,
            ..MooTarget::default()
        };
        let mut output = MooOutput::default();
        unsafe {
            assert_eq!(moo_runtime_configure(runtime, 2, 90, 60, 25, 18, 100, 0), 0);
            assert_eq!(
                moo_runtime_tick(runtime, &frame, &target, 1, &mut output),
                0
            );
            frame.now_ms = 50;
            assert_eq!(moo_runtime_configure(runtime, 2, 90, 60, 25, 18, 100, 0), 0);
            assert_eq!(
                moo_runtime_tick(runtime, &frame, &target, 1, &mut output),
                0
            );
            frame.now_ms = 100;
            assert_eq!(
                moo_runtime_tick(runtime, &frame, &target, 1, &mut output),
                1
            );
            moo_runtime_destroy(runtime);
        }
    }
}
