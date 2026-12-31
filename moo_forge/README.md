# MooClient Forge adapter (Minecraft 1.8.9)

This mod connects the MooClient Rust engines to real client state. It does not load or use `libslinky.dll`. The launcher can install the built `modules/MooClient-1.8.9.jar` into a Forge 1.8.9 client. A plain Lunar Client installation without Forge cannot load this JAR.

## Build

Use 64-bit Windows, JDK 8, Rust, the original Minecraft 1.8.9 client in `%APPDATA%\.minecraft`, and the pinned Forge dependencies in `build.ps1`:

```powershell
.\moo_forge\build.ps1
```

The script builds `moo_runtime.dll`, compiles and tests the Java adapter, bundles the DLL in the mod JAR, remaps the mod for Forge 1.8.9, and copies it to `modules/MooClient-1.8.9.jar`. `-CompileOnly` verifies Java sources without rebuilding the native runtime; `-PrepareOnly` prepares the Java classpath.

The build selects the `x86_64-pc-windows-msvc` Rust target. The bundled DLL therefore does not depend on MinGW runtime DLLs.

At startup, the mod extracts its bundled DLL into `%LOCALAPPDATA%\MooClient\native` under a SHA-256 versioned name, verifies the extracted bytes, and loads it by JNI. It reads `%APPDATA%\MooClient\config.json` and watches for changes every 100 ms. The switches are `mod_aim_assist` and `mod_jump_reset`. JumpReset uses `jump_reset_delay_ms` (default 0) and `jump_reset_max_wait_ms` (default 180).

## Runtime behavior

At the end of a client tick, the adapter sends the local player's position, eye height, camera angles, input and screen state, and eligible visible players to `moo_runtime`. Normal and Human apply the returned camera deltas on the game thread. The selected target must be alive, visible, a different player, and outside the local player's team. The Rust engine applies range, field of view, reaction and speed limits. Aim Assist resets when focus or target is lost, the GUI is open, the player stops attacking, or there is no world.

The external MooClient menu uses a fresh `hud-<game PID>.state` heartbeat in `%APPDATA%\MooClient` to tell the adapter when it is open. An open menu pauses both engines. A missing or stale heartbeat is treated as closed, so the mod also works without the HUD process.

JumpReset sends local `hurtTime`, grounded and safety state to the native engine and uses the game's ordinary `jump()` method only when that engine returns a one-shot jump. It cancels on an open GUI, lost focus, death, water, lava, riding or flying.

The mod reads the persisted config directly, so the last enabled settings remain active while Minecraft is running even if the external launcher or HUD is closed. Reopen the HUD to change them, or close the game to stop the mod.

Silent requires a separate movement-packet integration. The HUD offers Normal and Human; an old configuration containing `aim_modo: "silent"` uses Normal in this adapter. A native result tagged as server-only is never applied as a camera change.
