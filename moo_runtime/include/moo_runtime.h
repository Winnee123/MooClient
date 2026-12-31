#ifndef MOO_RUNTIME_H
#define MOO_RUNTIME_H

#include <stddef.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

typedef struct MooRuntime MooRuntime;

typedef struct MooTarget {
    uint64_t id;
    double x, y, z, height;
    uint8_t eligible;
    uint8_t visible;
} MooTarget;

typedef struct MooFrame {
    uint64_t now_ms;
    uint8_t enabled, focused, menu_open, attacking, using_item, mining;
    double player_x, player_y, player_z, eye_height, yaw, pitch;
} MooFrame;

typedef struct MooOutput {
    uint32_t kind; /* 0=none, 1=camera delta, 2=server absolute rotation */
    uint64_t target_id;
    double yaw;
    double pitch;
} MooOutput;

uint32_t moo_abi_version(void);
MooRuntime *moo_runtime_create(void);
void moo_runtime_destroy(MooRuntime *runtime);
int32_t moo_runtime_configure(MooRuntime *runtime, uint32_t mode,
    uint32_t fov_degrees, uint32_t range_tenths,
    uint32_t yaw_speed_tenths, uint32_t pitch_speed_tenths,
    uint32_t reaction_ms, uint32_t variation_percent);
int32_t moo_runtime_tick(MooRuntime *runtime, const MooFrame *frame,
    const MooTarget *targets, size_t target_count, MooOutput *output);
int32_t moo_runtime_reset(MooRuntime *runtime);

#ifdef __cplusplus
}
#endif
#endif
