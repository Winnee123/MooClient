# MooClient

Cliente independiente para Minecraft 1.8.9. El HUD y launcher están en `moo_core` y `moo_dll_test`; el complemento Forge en `moo_forge` toma snapshots del juego y llama por JNI a `moo_runtime`, que ejecuta los motores Rust de Aim Assist y Jump Reset. La opción Slinky del launcher permanece separada.

Consulta [MooClient.md](MooClient.md) para instalarlo y usarlo. En Windows x64 con JDK 8, Rust y Minecraft 1.8.9 local, ejecuta `./build.ps1` para compilar y probar el JAR y el launcher. El JAR final queda en `modules/MooClient-1.8.9.jar`.
