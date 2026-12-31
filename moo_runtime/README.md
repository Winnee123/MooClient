# Integración del runtime nativo

Este crate entrega el motor de Aim Assist mediante una ABI C. No es un agente JNI ni un adaptador de Minecraft: el componente anfitrión debe obtener el estado real del juego y aplicar la salida.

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

Para Minecraft 1.8.9 hacen falta, como mínimo, una conexión válida con la JVM del proceso, acceso al classloader correcto del cliente, resolución de las clases y campos de jugador/mundo/entidades de la distribución concreta, conversión de entidades a snapshots, y aplicación de deltas de cámara. Silent necesita además una integración de paquetes compatible y separada.

No se debe asumir que los nombres MCP están presentes en Lunar u otra distribución: pueden estar ofuscados, remapeados o cargados por un classloader propio. Tampoco es seguro llamar a `FindClass` desde cualquier hilo nativo y esperar que encuentre clases del cliente. El adaptador debe resolver las clases desde el classloader de juego y respetar el ciclo/hilo del cliente.

## Estado

La ABI y el motor Rust están implementados en este repositorio. No hay todavía un adaptador JVM/Minecraft ni una fuente de snapshots reales. Por ello, Aim Assist sigue siendo **no integrado in-game**. La compilación y las pruebas deben ejecutarse en Windows con la toolchain Rust antes de distribuir la DLL.
