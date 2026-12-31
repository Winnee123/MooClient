# MooClient · Minecraft 1.8.9

## Arquitectura independiente

`MooClient.exe` contiene el HUD y un agente Java de arranque. El agente incluye
`moo_runtime.dll` y usa JNI para enviar al motor Rust el estado del juego. El
agente lee las entidades y aplica los deltas de cámara o el salto en el hilo
del juego. Esta ruta no carga `libslinky.dll` ni utiliza Forge.

```text
MooClient.exe / HUD ── config.json ──► agente Java al inicio de Lunar
                                            │ estado por tick / JNI
                                            ▼
                                     moo_runtime.dll
                                            │ Aim Assist / Jump Reset
                                            ▼
                                     cámara y salto del juego
```

`moo_agent` resuelve los miembros de Minecraft 1.8.9 por reflexión en la JVM
iniciada por Lunar. El argumento `-javaagent` debe configurarse en un perfil
de Lunar antes de iniciar la partida; el EXE ya extrae el agente integrado,
pero todavía no configura ese argumento automáticamente. La sesión de juego
abierta previamente no puede cargarlo a posteriori.

El launcher solo indica que MooClient está activo después de recibir un
`bridge.status` reciente con ticks de mundo. Los contadores `aim_applied` y
`jump_applied` permiten comprobar acciones reales sin guardar datos de
jugadores. El modo Silent permanece deshabilitado porque necesita un adaptador
de paquetes; Normal y Human aplican deltas de cámara.

## Estado de validación

Pasaron las pruebas Rust, las llamadas JNI con Java 8 y con la JRE 17 de Lunar,
la resolución de miembros del JAR vanilla 1.8.9 y una partida sintética que
verificó giro de cámara y un único Jump Reset. **Todavía no se ha validado el
agente dentro de Lunar 1.8.9 sin Forge ni frente a un jugador real.** Los
módulos siguen marcados como pendientes en el HUD hasta completar esa prueba.

## Compilación

En Windows con Rust MSVC, Visual Studio C++ y un JDK con `javac` y `jar`:

```powershell
.\build.ps1
```

El script compila y prueba el runtime, empaqueta el agente con la DLL, ejecuta
las pruebas del launcher y genera `dist/MooClient.exe`. Los detalles del
agente y sus pruebas están en `moo_agent/README.md`.
