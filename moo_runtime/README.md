# Integración del runtime nativo

Este crate entrega los motores de Aim Assist y Jump Reset mediante una ABI C y los métodos JNI de `moo.MooNative`. El agente Java de MooClient debe obtener el estado real del juego y aplicar la salida; esta DLL no busca la JVM ni lee memoria de otros procesos.

## Puente JNI

`moo.MooNative` expone `create`, `destroy`, `configure`, `aimTick` y `jumpTick`. Java entrega un snapshot por tick. Un contexto inexistente devuelve `-1`, datos inválidos devuelven `-2` y un fallo interno devuelve `-3`.

`aimTick` recibe el jugador como seis valores `x, y, z, eyeHeight, yaw, pitch`. Cada objetivo ocupa cuatro valores `x, y, z, height`; sus flags indican elegibilidad y visibilidad. La salida `1` indica deltas de cámara. La salida `2` indica rotación absoluta para servidor y requiere una integración distinta antes de habilitar Silent.

`jumpTick` devuelve `1` una vez cuando corresponde pedir un salto. Sus flags representan habilitado, suelo, vida, foco, pantalla abierta, agua, lava, montura y vuelo (bits 0 a 8). Tras `delayMs` y `maxWaitMs` recibe `chancePct`, `accuracyMinPct` y `accuracyMaxPct` como enteros entre 0 y 100. El mínimo debe ser menor o igual que el máximo. Los valores 100, 100 y 100 conservan el comportamiento anterior. Ambos motores requieren un reloj monotónico.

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

## Lo que aún debe implementar el adaptador del juego

Para Minecraft 1.8.9 hacen falta, como mínimo, un agente cargado al iniciar la JVM, acceso al classloader correcto del cliente, resolución de las clases y campos de jugador/mundo/entidades de la distribución concreta, conversión de entidades a snapshots y aplicación de deltas de cámara. Silent necesita además una integración de paquetes compatible y separada.

No se debe asumir que los nombres MCP están presentes en Lunar u otra distribución: pueden estar ofuscados, remapeados o cargados por un classloader propio. Tampoco es seguro llamar a `FindClass` desde cualquier hilo nativo y esperar que encuentre clases del cliente. El adaptador debe resolver las clases desde el classloader de juego y respetar el ciclo/hilo del cliente.

## Estado

La ABI C, el puente JNI y ambos motores Rust están implementados. La conexión con el Lunar 1.8.9 instalado y el comportamiento de Aim Assist y Jump Reset aún necesitan una prueba dentro del juego; compilar los motores por sí solo no verifica esa integración.
