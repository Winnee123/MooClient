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
Normal y Human, y solicita un salto cuando Jump Reset lo indica. En Silent
convierte los ángulos absolutos del motor a un giro visible por la ruta más
corta y usa el mismo método de cámara. No modifica paquetes de red.

Durante el seguimiento, el agente puede solicitar una actualización de cámara
cada 8 ms. Solo se admite una tarea pendiente. Las tareas con más de 100 ms
de retraso liberan los controles y actualizan el estado de espera o pausa
sin ejecutar entradas atrasadas ni incrementar el contador de ticks.
El motor limita cada giro según el tiempo transcurrido
y cede al movimiento manual. Si la mira ya está sobre un jugador, el puente
deja de corregir. El movimiento y la lectura del daño conservan su propio
intervalo. El agente lee la configuración fuera del hilo del juego.

`Movement` resuelve Sprint y No Jump Delay de forma independiente. Si falta
un miembro opcional, el HUD deshabilita solo la función afectada. Sprint
cede el control a la tecla manual y no intenta reiniciar la carrera en el
aire o durante el daño. No Jump Delay solo quita la espera en el suelo con
la tecla de salto pulsada. En ese caso Jump Reset registra el golpe sin
solicitar otro salto.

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

Después de compilar el agente, ejecuta `.\test\run-fake.ps1` desde
`moo_agent` para probar cada adaptador con datos sintéticos en un directorio
aislado. Si tienes instalado el JAR vanilla de Minecraft 1.8.9, puedes usar
`.\test\run-bindings.ps1` para comprobar la resolución de campos y métodos
sin iniciar el juego. Ambos scripts admiten `-JavaExe`.

## Ajustes y estado

El agente lee `%APPDATA%\MooClient\config.json`. Para una prueba aislada se
puede pasar `-Dmooclient.config=<ruta-absoluta>` en los argumentos JVM. La
configuración se vuelve a leer mientras corre el juego. El agente ignora
`mod_aim_assist` y `mod_jump_reset` incluso si un perfil antiguo los dejó
activados. Lee los porcentajes `jump_reset_chance_pct`,
`jump_reset_accuracy_min_pct` y `jump_reset_accuracy_max_pct` con valor
predeterminado de 100.

El protocolo 7 añade las preferencias de `ModuleOptions` a la configuración.
El agente las comprueba al recargar el archivo y el hilo del juego las aplica
en el próximo ciclo. Los ajustes conservan sus límites y valores iniciales
cuando se lee un perfil anterior. Las preferencias locales de menú y avisos
se guardan en el HUD.

Los protocolos 6 y 7 exigen una señal reciente en
`%LOCALAPPDATA%\MooClient\session.status`. El HUD publica `active`, `pid`,
`game_pid`, `aim`, `jump` y `updated_ms` cada 250 ms mientras haya módulos
activos y el juego tenga el foco. Cuando se activa un módulo de movimiento
se incluyen los dos campos `sprint` y `no_jump_delay` antes de `updated_ms`.
El campo opcional `modules` contiene la máscara de funciones adicionales,
en el orden de `EXTENSIONES` en `moo_core/src/modules.rs`. El HUD no
envía este campo si la máscara es cero. Cada ciclo comprueba los permisos y el PID
del juego. La señal se desactiva al cerrar el HUD y caduca a los 750 ms si
se interrumpe. Para pruebas aisladas se puede usar `-Dmooclient.session=<ruta-absoluta>`.

El puente escribe `%LOCALAPPDATA%\MooClient\bridge.status` con el estado y
contadores `world_ticks`, `aim_applied` y `jump_applied`. `waiting_game`,
`mapped` y `waiting_world` indican fases de conexión. `ready` exige un ciclo
con jugador y mundo cargados. `paused` pide al HUD que suspenda los clics al
abrir una pantalla o perder el foco. El campo `movement` usa el bit 0 para
Sprint y el bit 1 para No Jump Delay. Para confirmar un giro comprueba que
aumente `aim_applied`. Los estados `error_mapping_or_schedule` y `error_tick` desactivan
el puente.

En `bridge.status`, los protocolos 6 y 7 requieren el campo `modules` incluso
cuando no se detecta ninguna función adicional. La máscara de la sesión
se cruza con las funciones disponibles en ese momento. En una pantalla
abierta solo se aceptan permisos de inventario y cada acción vuelve a
comprobar la clase de pantalla. El agente publica los marcadores por JNI
en un búfer de Windows asociado al PID, sin escribir listas de entidades en
el disco. La [guía de módulos](../MODULES.md) recoge los límites por función.

La máscara de los protocolos 6 y 7 se intercambia como entero decimal de 32 bits
sin signo. El bit 31 de Timer solo se anuncia en una partida privada sin
LAN y el adaptador vuelve a comprobar el mundo antes de modificar el reloj.
La lectura adicional de cámara entre ciclos de juego solo actualiza el
HUD. Las perspectivas F5 requieren matrices recientes del mundo actual
y visibilidad desde los ojos del jugador y desde la cámara.

Durante el dibujo, la primera fila `status` informa de la cámara y del
estado de la lectura incluso sin objetivos. La proyección de entidades
incluye la distancia en décimas de bloque. Un error de publicación temporal
se reintenta al siguiente ciclo. `visual_fullbright_brightness` y
`visual_anti_debuff_reduction` son porcentajes de la configuración del HUD.
`visual_fullbright_fade_ms` indica el tiempo de transición de gamma y
`visual_trajectories_ghost` habilita la simulación de arco sin tensar.
El HUD selecciona la página según el protocolo que anuncia el proceso activo.
El protocolo 5 usa `Local\MooClient.Hud.v4.{pid}` con 4 KiB para los
marcadores básicos. Los protocolos 6 y 7 usan `Local\MooClient.Hud.v5.{pid}`
con 16 KiB. Al cambiar de protocolo o proceso, el lector descarta la
página y los marcadores anteriores.
Cada fila incluye el tipo, cuatro coordenadas normalizadas y una etiqueta.
Después pueden aparecer la distancia y un campo con datos separados por
`|`. Las muestras de actores admiten vida, máximo, nombre mostrado, equipo,
efectos con partículas, equipo de juego, fuerza y dos indicadores opcionales
de los filtros locales. Los objetos incluyen identificador y cantidad,
los contenedores incluyen el tipo y el estado de la tapa y los proyectiles
incluyen el tipo y el nivel de aproximación. Los datos ausentes se omiten.
Los [ajustes de Visuals](../VISUALS.md) se aplican a las muestras visibles.
La compilación completa incluye una prueba de extremo a extremo entre una
JVM de prueba y el dibujado en Rust con el JAR de producción.

La carga del agente, la resolución de clases y el giro de Aim Assist se han
observado en Lunar 1.8.9. Jump Reset también produjo saltos en una partida,
pero la corrección de su momento de activación y el apagado de sesión todavía
requieren una prueba visual con el agente actualizado.
