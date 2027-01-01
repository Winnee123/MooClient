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
configuración se vuelve a leer mientras corre el juego. Los módulos también
requieren `%LOCALAPPDATA%\MooClient\session.status` activo y reciente; el
launcher lo renueva al seleccionar MooClient y lo desactiva al cerrarlo. Una
señal abandonada caduca en dos segundos. Para pruebas aisladas se puede usar
`-Dmooclient.session=<ruta-absoluta>`.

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
