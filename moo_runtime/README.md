# Integración del runtime nativo

Este crate entrega Aim Assist y JumpReset mediante una ABI C para Aim Assist y los métodos JNI de `moo.MooNative`. El adaptador Forge obtiene el estado real del juego y aplica la salida. La DLL no busca la JVM ni lee memoria del proceso.

## Puente JNI de Forge

`moo.MooNative` expone `create`, `destroy`, `configure`, `aimTick` y `jumpTick`. Cada contexto tiene motores persistentes para Aim Assist y JumpReset. Un identificador destruido o desconocido devuelve `-1`; arrays o valores inválidos devuelven `-2`; un fallo interno devuelve `-3`. `create` devuelve cero si falla.

`aimTick` recibe `player = [x, y, z, eyeHeight, yaw, pitch]`, `ids[N]`, `targets[N*4] = [x, y, z, height]`, `targetFlags[N]` (`1` elegible, `2` visible) y `output[2]`. Acepta hasta 4096 objetivos. Los bits de `flags` son: habilitado, foco, menú abierto, ataque, uso de objeto y minado (bits 0 a 5). Devuelve `0` sin ajuste, `1` para deltas de cámara y `2` para ángulos absolutos destinados al servidor. El adaptador no aplica `2` a la cámara.

`jumpTick` recibe `hurtTime`, `delayMs` y `maxWaitMs` y devuelve `1` solo cuando corresponde pedir un salto. Sus bits de `flags` son: habilitado, en suelo, vivo, foco, menú abierto o pausa, agua, lava, montado y vuelo (bits 0 a 8). Debe llamarse una vez por tick con tiempo monotónico en milisegundos. `configure` conserva la adquisición de Aim Assist si los ajustes efectivos no cambian.

## Orden de integración

1. El host crea un contexto con `moo_runtime_create()`.
2. Configura un modo y sus parámetros con `moo_runtime_configure()`.
3. En cada tick del cliente, construye un `MooFrame` con posición, altura de ojos, yaw/pitch, tiempo monotónico y estados de foco/GUI/ataque/uso de objeto/minado.
4. Construye un array `MooTarget` con entidades válidas. Los IDs deben ser estables mientras la entidad exista. `eligible` debe ser cero para el jugador local, aliados o entidades excluidas por la lógica del host.
5. Llama a `moo_runtime_tick()` y comprueba el resultado:
   - `0`: no hay salida.
   - `1`: `output.yaw` y `output.pitch` son deltas de cámara.
   - `2`: son ángulos absolutos para una integración de red compatible.
   - valor negativo: argumentos inválidos o fallo interno.
6. Destruye el contexto con `moo_runtime_destroy()` al terminar.

## Reglas de seguridad de la ABI

- No pases punteros nulos salvo `targets` cuando `target_count == 0`.
- No pases más de 4096 objetivos por tick.
- Los arrays y structs deben permanecer válidos durante la llamada; el runtime no conserva sus punteros.
- Usa un reloj monotónico en milisegundos para `now_ms`, no la hora del sistema.
- Mantén un contexto por instancia de cliente y no llames concurrentemente al mismo contexto.
- Ejecuta la aplicación de salida en el hilo/contexto que el cliente requiera. El runtime sólo calcula valores.
- `moo_runtime_configure` limita los parámetros a los rangos admitidos por MooCore.

## Adaptador del juego

`moo_forge` aporta el adaptador para Minecraft Forge 1.8.9. La ruta JNI requiere que el juego cargue ese mod; una instalación de Lunar sin Forge no puede cargar el JAR. Silent todavía requiere una integración de paquetes separada.

## Estado

La ABI, el puente JNI y ambos motores están implementados. Las pruebas Rust y una llamada JNI real desde JDK 8 verifican el intercambio de arrays y las respuestas. La ejecución dentro de Minecraft debe verificarse con el mod Forge y el cliente objetivo antes de distribuirla.
