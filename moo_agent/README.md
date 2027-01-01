# Agente de arranque de MooClient

Este agente conecta el motor nativo de MooClient con Minecraft 1.8.9 al
iniciarse la JVM mediante `-javaagent:<ruta-a-moo-agent.jar>`. No depende de
Forge. `MooAgent.premain` carga la DLL incluida en el JAR y arranca
`GameBridge`. Si falla el puente, informa un estado general y deja continuar
el juego.

`GameBridge` localiza la clase del juego cargada, resuelve sus miembros para
esta versión y agenda sus lecturas y cambios en el hilo del juego. En cada
ciclo entrega al motor JNI la posición del jugador, los objetivos elegibles y
las condiciones de entrada. Aplica deltas de cámara para Aim Assist en modos
Normal y Human, y solicita un salto cuando Jump Reset lo indica. El modo
Silent requiere una integración de paquetes adicional y no se aplica aquí.

## Compilación y pruebas locales

`build.ps1 -Production -NativeDll <ruta-a-moo_runtime.dll>` crea
`build/moo-agent.jar`, con `Premain-Class: moo.agent.MooAgent` y la DLL en
`native/win64/moo_runtime.dll`.

`build.ps1 -Test` crea un agente de diagnóstico separado y comprueba
`premain` y la lectura de ajustes en una JVM local. Solo el agente de prueba
escribe la marca `premain reached`. Con `-Production -Test -NativeDll <ruta>`
se comprueban también las firmas JNI, un delta de cámara para un objetivo de
prueba y una activación única de Jump Reset. Estas pruebas no verifican aún la
ejecución dentro de Lunar.

## Ajustes y estado

El agente lee `%APPDATA%\MooClient\config.json`. Para una prueba aislada se
puede pasar `-Dmooclient.config=<ruta-absoluta>` en los argumentos JVM. La
configuración se vuelve a leer mientras corre el juego. El agente ignora
`mod_aim_assist` y `mod_jump_reset` incluso si un perfil antiguo los dejó
activados. Lee los porcentajes `jump_reset_chance_pct`,
`jump_reset_accuracy_min_pct` y `jump_reset_accuracy_max_pct` con valor
predeterminado de 100.

El protocolo 2 exige una señal reciente en
`%LOCALAPPDATA%\MooClient\session.status`. El HUD publica `active`, `pid`,
`game_pid`, `aim`, `jump` y `updated_ms` cada 250 ms mientras haya módulos
activos y el juego tenga el foco. Cada ciclo comprueba los permisos y el PID
del juego. La señal se desactiva al cerrar el HUD y caduca a los 750 ms si
se interrumpe. Para pruebas aisladas se puede usar `-Dmooclient.session=<ruta-absoluta>`.

El puente escribe `%LOCALAPPDATA%\MooClient\bridge.status` con el estado y
contadores `world_ticks`, `aim_applied` y `jump_applied`. `waiting_game`,
`mapped` y `waiting_world` indican fases de conexión; `ready` exige un ciclo
con jugador y mundo cargados. `ready` por sí solo no prueba que Aim Assist
haya movido la cámara: para eso debe aumentar `aim_applied` durante una
prueba real. Los estados `error_mapping_or_schedule` y `error_tick` desactivan
el puente.

La carga del agente, la resolución de clases y el giro de Aim Assist se han
observado en Lunar 1.8.9. Jump Reset también produjo saltos en una partida,
pero la corrección de su momento de activación y el apagado de sesión todavía
requieren una prueba visual con el agente actualizado.
