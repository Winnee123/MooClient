# MooClient · Minecraft 1.8.9

## Uso actual

Abre `MooClient.exe`, inicia sesión y selecciona **MooClient**. El launcher inicia el HUD local. Dentro de la ventana de Minecraft, **Shift derecho** abre el ClickGUI. La configuración del HUD y los módulos se guarda en `%APPDATA%\\MooClient\\config.json`.

## Runtime nativo

El repositorio incorpora `moo_runtime`, un crate Rust separado que produce una DLL nativa (`cdylib`) y expone una ABI C versionada. Su responsabilidad es ejecutar motores Rust con snapshots que le entrega un adaptador del cliente de juego:

```text
MooClient.exe / HUD
       │ configuración y estado de módulos
       ▼
moo_runtime.dll  (ABI C)
       │ snapshots + salida de rotación
       ▼
adaptador del cliente Minecraft 1.8.9
       │ datos reales y aplicación en el hilo de juego
       ▼
JVM / cliente
```

La ABI se define en `moo_runtime/include/moo_runtime.h`. El host crea un contexto con `moo_runtime_create`, configura el modo con `moo_runtime_configure` y llama a `moo_runtime_tick` con un snapshot por tick. Cada objetivo lleva un identificador opaco `u64`, coordenadas, altura y flags de elegibilidad/visibilidad. La salida distingue rotación relativa de cámara (Normal/Human) y rotación absoluta para servidor (Silent). Los códigos negativos indican argumentos inválidos; `0` significa que el motor no produjo salida.

**Límite importante:** esta DLL no descubre ni se adjunta por sí sola a la JVM, no localiza clases/objetos de Minecraft y no lee entidades. Tampoco aplica rotaciones ni intercepta paquetes. Es la capa de motor/ABI, no el adaptador de juego. El host debe suministrar datos reales, llamar desde un contexto seguro y aplicar la salida según el modo. Por tanto Aim Assist todavía no debe marcarse como funcional dentro de Minecraft.

## Aim Assist

La selección y el cálculo están en `moo_core/src/aim_assist.rs`. Normal y Human producen deltas de cámara; Silent produce una rotación absoluta que requiere integración separada de paquetes. La DLL conserva el motor entre ticks para mantener objetivo y temporización de Human. La configuración se limita con las mismas reglas del HUD.

## Compilación

Desde la raíz del repositorio:

```powershell
cargo build --manifest-path moo_runtime/Cargo.toml --release
```

El artefacto esperado en Windows es `moo_runtime/target/release/moo_runtime.dll`. El header C se puede incluir desde un host nativo. No se ha verificado esta compilación ni una integración in-game en este cambio; debe ejecutarse en Windows con la toolchain Rust instalada antes de distribuirla.
