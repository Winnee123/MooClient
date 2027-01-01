//! JNI adapter for `moo.MooNative` in the standalone startup agent. Java
//! supplies game snapshots; this module validates arrays and calls MooCore.

use super::{
    moo_runtime_configure, moo_runtime_tick, MooFrame, MooOutput, MooRuntime, MooTarget,
    MAX_TARGETS,
};
use jni::objects::{JByteArray, JClass, JDoubleArray, JLongArray};
use jni::sys::{jint, jlong};
use jni::JNIEnv;
use moo_core::jump_reset::{Settings as JumpSettings, Snapshot as JumpSnapshot};
use std::collections::HashMap;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::{Mutex, OnceLock};

const INVALID_CONTEXT: jint = -1;
const INVALID_INPUT: jint = -2;
const INTERNAL_ERROR: jint = -3;

#[derive(Default)]
struct Registry {
    next: jlong,
    contexts: HashMap<jlong, MooRuntime>,
}

static REGISTRY: OnceLock<Mutex<Registry>> = OnceLock::new();

fn registry() -> &'static Mutex<Registry> {
    REGISTRY.get_or_init(|| Mutex::new(Registry::default()))
}

fn with_runtime<T>(handle: jlong, f: impl FnOnce(&mut MooRuntime) -> T) -> Result<T, jint> {
    if handle <= 0 {
        return Err(INVALID_CONTEXT);
    }
    let mut guard = registry().lock().map_err(|_| INTERNAL_ERROR)?;
    let runtime = guard.contexts.get_mut(&handle).ok_or(INVALID_CONTEXT)?;
    Ok(f(runtime))
}

#[no_mangle]
pub extern "system" fn Java_moo_MooNative_publishHud(
    env: JNIEnv<'_>,
    _class: JClass<'_>,
    handle: jlong,
    frame: JByteArray<'_>,
) -> jint {
    catch_unwind(|| {
        if !matches!(env.get_array_length(&frame), Ok(0..=16384)) {
            return INVALID_INPUT;
        }
        let Ok(bytes) = env.convert_byte_array(&frame) else {
            return INVALID_INPUT;
        };
        with_runtime(handle, |_| {
            if moo_core::visible::publish(&bytes) {
                0
            } else {
                INTERNAL_ERROR
            }
        })
        .unwrap_or(INVALID_CONTEXT)
    })
    .unwrap_or(INTERNAL_ERROR)
}

#[no_mangle]
pub extern "system" fn Java_moo_MooNative_create(_env: JNIEnv<'_>, _class: JClass<'_>) -> jlong {
    catch_unwind(|| {
        let Ok(mut guard) = registry().lock() else {
            return 0;
        };
        let Some(next) = guard.next.checked_add(1) else {
            return 0;
        };
        guard.next = next;
        guard.contexts.insert(next, MooRuntime::default());
        next
    })
    .unwrap_or(0)
}

#[no_mangle]
pub extern "system" fn Java_moo_MooNative_destroy(
    _env: JNIEnv<'_>,
    _class: JClass<'_>,
    handle: jlong,
) {
    let _ = catch_unwind(|| {
        if let Ok(mut guard) = registry().lock() {
            guard.contexts.remove(&handle);
        }
    });
}

#[allow(clippy::too_many_arguments)]
#[no_mangle]
pub extern "system" fn Java_moo_MooNative_configure(
    _env: JNIEnv<'_>,
    _class: JClass<'_>,
    handle: jlong,
    mode: jint,
    fov: jint,
    range: jint,
    yaw_speed: jint,
    pitch_speed: jint,
    reaction_ms: jint,
    variation_percent: jint,
) -> jint {
    catch_unwind(AssertUnwindSafe(|| {
        let values = [
            mode,
            fov,
            range,
            yaw_speed,
            pitch_speed,
            reaction_ms,
            variation_percent,
        ];
        if values.iter().any(|&value| value < 0) {
            return INVALID_INPUT;
        }
        with_runtime(handle, |runtime| unsafe {
            moo_runtime_configure(
                runtime,
                mode as u32,
                fov as u32,
                range as u32,
                yaw_speed as u32,
                pitch_speed as u32,
                reaction_ms as u32,
                variation_percent as u32,
            )
        })
        .unwrap_or_else(|error| error)
    }))
    .unwrap_or(INTERNAL_ERROR)
}

fn aim_frame(now_ms: jlong, flags: jint, player: [f64; 6]) -> Result<MooFrame, jint> {
    if now_ms < 0 {
        return Err(INVALID_INPUT);
    }
    Ok(MooFrame {
        now_ms: now_ms as u64,
        enabled: (flags & (1 << 0) != 0) as u8,
        focused: (flags & (1 << 1) != 0) as u8,
        menu_open: (flags & (1 << 2) != 0) as u8,
        attacking: (flags & (1 << 3) != 0) as u8,
        using_item: (flags & (1 << 4) != 0) as u8,
        mining: (flags & (1 << 5) != 0) as u8,
        player_x: player[0],
        player_y: player[1],
        player_z: player[2],
        eye_height: player[3],
        yaw: player[4],
        pitch: player[5],
    })
}

fn aim_targets(ids: &[jlong], values: &[f64], flags: &[i8]) -> Vec<MooTarget> {
    ids.iter()
        .enumerate()
        .map(|(index, &id)| {
            let start = index * 4;
            let bits = flags[index] as u8;
            MooTarget {
                id: id as u64,
                x: values[start],
                y: values[start + 1],
                z: values[start + 2],
                height: values[start + 3],
                eligible: (bits & 1 != 0) as u8,
                visible: (bits & 2 != 0) as u8,
            }
        })
        .collect()
}

#[allow(clippy::too_many_arguments)]
#[no_mangle]
pub extern "system" fn Java_moo_MooNative_aimTick(
    env: JNIEnv<'_>,
    _class: JClass<'_>,
    handle: jlong,
    now_ms: jlong,
    flags: jint,
    player: JDoubleArray<'_>,
    ids: JLongArray<'_>,
    targets: JDoubleArray<'_>,
    target_flags: JByteArray<'_>,
    output: JDoubleArray<'_>,
) -> jint {
    catch_unwind(AssertUnwindSafe(|| {
        if player.is_null()
            || ids.is_null()
            || targets.is_null()
            || target_flags.is_null()
            || output.is_null()
        {
            return INVALID_INPUT;
        }
        let lengths = (
            env.get_array_length(&player),
            env.get_array_length(&ids),
            env.get_array_length(&targets),
            env.get_array_length(&target_flags),
            env.get_array_length(&output),
        );
        let (Ok(player_len), Ok(count), Ok(values_len), Ok(flags_len), Ok(output_len)) = lengths
        else {
            return INVALID_INPUT;
        };
        let count = count as usize;
        if player_len < 6
            || output_len < 2
            || count > MAX_TARGETS
            || values_len as usize != count * 4
            || flags_len as usize != count
        {
            return INVALID_INPUT;
        }

        let mut player_values = [0.0; 6];
        let mut ids_values = vec![0; count];
        let mut target_values = vec![0.0; count * 4];
        let mut flags_values = vec![0; count];
        if env
            .get_double_array_region(&player, 0, &mut player_values)
            .is_err()
            || env.get_long_array_region(&ids, 0, &mut ids_values).is_err()
            || env
                .get_double_array_region(&targets, 0, &mut target_values)
                .is_err()
            || env
                .get_byte_array_region(&target_flags, 0, &mut flags_values)
                .is_err()
        {
            return INVALID_INPUT;
        }
        let Ok(frame) = aim_frame(now_ms, flags, player_values) else {
            return INVALID_INPUT;
        };
        let targets = aim_targets(&ids_values, &target_values, &flags_values);
        let mut result = MooOutput::default();
        let kind = with_runtime(handle, |runtime| unsafe {
            moo_runtime_tick(
                runtime,
                &frame,
                targets.as_ptr(),
                targets.len(),
                &mut result,
            )
        })
        .unwrap_or_else(|error| error);
        if kind >= 0
            && env
                .set_double_array_region(&output, 0, &[result.yaw, result.pitch])
                .is_err()
        {
            return INTERNAL_ERROR;
        }
        kind
    }))
    .unwrap_or(INTERNAL_ERROR)
}

fn jump_snapshot(flags: jint, hurt_time: jint) -> Result<(bool, JumpSnapshot), jint> {
    let hurt_time = u8::try_from(hurt_time).map_err(|_| INVALID_INPUT)?;
    Ok((
        flags & 1 != 0,
        JumpSnapshot {
            hurt_time,
            on_ground: flags & (1 << 1) != 0,
            alive: flags & (1 << 2) != 0,
            focused: flags & (1 << 3) != 0,
            screen_open: flags & (1 << 4) != 0,
            in_water: flags & (1 << 5) != 0,
            in_lava: flags & (1 << 6) != 0,
            riding: flags & (1 << 7) != 0,
            flying: flags & (1 << 8) != 0,
            paused: false,
        },
    ))
}

fn jump_settings(
    delay_ms: jint,
    max_wait_ms: jint,
    chance_pct: jint,
    accuracy_min_pct: jint,
    accuracy_max_pct: jint,
) -> Result<JumpSettings, jint> {
    if delay_ms < 0
        || max_wait_ms < 0
        || !(0..=100).contains(&chance_pct)
        || !(0..=100).contains(&accuracy_max_pct)
        || !(0..=accuracy_max_pct).contains(&accuracy_min_pct)
    {
        return Err(INVALID_INPUT);
    }
    Ok(JumpSettings {
        delay_ms: delay_ms as u64,
        max_wait_ms: max_wait_ms as u64,
        chance_pct: chance_pct as u8,
        accuracy_min_pct: accuracy_min_pct as u8,
        accuracy_max_pct: accuracy_max_pct as u8,
    })
}

#[allow(clippy::too_many_arguments)]
#[no_mangle]
pub extern "system" fn Java_moo_MooNative_jumpTick(
    _env: JNIEnv<'_>,
    _class: JClass<'_>,
    handle: jlong,
    now_ms: jlong,
    flags: jint,
    hurt_time: jint,
    delay_ms: jint,
    max_wait_ms: jint,
    chance_pct: jint,
    accuracy_min_pct: jint,
    accuracy_max_pct: jint,
) -> jint {
    catch_unwind(AssertUnwindSafe(|| {
        if now_ms < 0 {
            return INVALID_INPUT;
        }
        let Ok((enabled, snapshot)) = jump_snapshot(flags, hurt_time) else {
            return INVALID_INPUT;
        };
        let Ok(settings) = jump_settings(
            delay_ms,
            max_wait_ms,
            chance_pct,
            accuracy_min_pct,
            accuracy_max_pct,
        ) else {
            return INVALID_INPUT;
        };
        with_runtime(handle, |runtime| {
            runtime
                .jump
                .tick(snapshot, enabled, settings, now_ms as u64) as jint
        })
        .unwrap_or_else(|error| error)
    }))
    .unwrap_or(INTERNAL_ERROR)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn aim_flags_and_target_arrays_have_the_expected_layout() {
        let frame = aim_frame(25, 0b00_1011, [1.0, 2.0, 3.0, 1.62, 30.0, -4.0]).unwrap();
        assert_eq!(frame.now_ms, 25);
        assert_eq!((frame.enabled, frame.focused, frame.attacking), (1, 1, 1));
        assert_eq!((frame.menu_open, frame.using_item, frame.mining), (0, 0, 0));
        let targets = aim_targets(&[42], &[4.0, 5.0, 6.0, 1.8], &[0b11]);
        assert_eq!(targets[0].id, 42);
        assert_eq!((targets[0].eligible, targets[0].visible), (1, 1));
        assert_eq!(targets[0].z, 6.0);
    }

    #[test]
    fn jump_flags_drive_one_jump_and_respect_delay_and_cancellation() {
        let mut runtime = MooRuntime::default();
        let settings = jump_settings(40, 100, 100, 100, 100).unwrap();
        let active = 0b00_001111;
        let (enabled, clear) = jump_snapshot(active, 0).unwrap();
        assert!(!runtime.jump.tick(clear, enabled, settings, 0));
        let (_, hurt) = jump_snapshot(active, 10).unwrap();
        assert!(!runtime.jump.tick(hurt, enabled, settings, 10));
        assert!(!runtime.jump.tick(hurt, enabled, settings, 30));
        assert!(runtime.jump.tick(hurt, enabled, settings, 50));
        assert!(!runtime.jump.tick(hurt, enabled, settings, 51));

        let (_, clear) = jump_snapshot(active, 0).unwrap();
        runtime.jump.tick(clear, enabled, settings, 60);
        let (_, menu) = jump_snapshot(active | (1 << 4), 10).unwrap();
        assert!(!runtime.jump.tick(menu, enabled, settings, 70));
        let (_, hurt) = jump_snapshot(active, 9).unwrap();
        assert!(!runtime.jump.tick(hurt, enabled, settings, 120));
    }

    #[test]
    fn rejects_invalid_jump_time_and_hurt_counter() {
        assert!(jump_settings(-1, 100, 100, 100, 100).is_err());
        assert!(jump_settings(0, -1, 100, 100, 100).is_err());
        assert!(jump_snapshot(0, -1).is_err());
        assert!(jump_snapshot(0, 256).is_err());
        assert!(aim_frame(-1, 0, [0.0; 6]).is_err());
    }

    #[test]
    fn jump_percentages_keep_their_order_and_reject_invalid_ranges() {
        let settings = jump_settings(0, 180, 38, 25, 90).unwrap();
        assert_eq!(settings.chance_pct, 38);
        assert_eq!(settings.accuracy_min_pct, 25);
        assert_eq!(settings.accuracy_max_pct, 90);
        assert!(jump_settings(0, 180, 0, 0, 100).is_ok());
        for (chance, min, max) in [
            (-1, 0, 100),
            (101, 0, 100),
            (100, -1, 100),
            (100, 85, 84),
            (100, 0, 101),
        ] {
            assert_eq!(jump_settings(0, 180, chance, min, max), Err(INVALID_INPUT));
        }
    }
}
