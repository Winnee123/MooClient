# MooClient · Minecraft 1.8.9

## Instalación y uso

MooClient usa un complemento propio para **Forge 1.8.9 en Windows x64**. Al iniciar sesión en `MooClient.exe` y elegir **MooClient**, el launcher instala `MooClient-1.8.9.jar` en `%APPDATA%\.minecraft\mods\1.8.9\`. Si encuentra un JAR anterior con ese nombre, lo conserva como `.jar.disabled`. Inicia o reinicia Minecraft con el perfil Forge 1.8.9 después de la instalación. Si tu instancia usa otro *Game Directory*, copia el JAR de `modules\MooClient-1.8.9.jar` a su carpeta `mods\1.8.9\`.

Dentro del juego, **Shift derecho** abre el ClickGUI. Activa **combat → aim assist** o **move → jump reset**. El HUD guarda sus opciones en `%APPDATA%\MooClient\config.json` y el complemento Forge lee ese mismo archivo. MooClient y Slinky son opciones separadas; Aim Assist y Jump Reset no cargan `libslinky.dll`.

Aim Assist ajusta la cámara hacia jugadores visibles y elegibles mientras mantienes ataque, con el juego enfocado y sin menú, uso de objeto o minado. **Normal** aplica un límite por tick a yaw y pitch. **Human** añade reacción y variación suave. **Silent** permanece deshabilitado en el menú porque necesitaría una integración de paquetes; una configuración antigua de Silent se interpreta como Normal. Los valores de cada modo se conservan en el JSON.

Jump Reset detecta el inicio de daño del jugador y solicita un salto una sola vez al tocar el suelo. Se cancela al perder foco, abrir una pantalla, morir, entrar en agua o lava, montar o volar. `jump_reset_delay_ms` vale 0 por defecto y `jump_reset_max_wait_ms` vale 180; ambos se pueden ajustar en `config.json` entre 0 y 2000 ms, con el retraso limitado a la ventana de espera.

El perfil común de Lunar Client no carga este complemento Forge. Para Aim Assist y Jump Reset usa una instancia que admita mods Forge 1.8.9. Los demás módulos del catálogo conservan su disponibilidad actual; **pending** indica que carecen de integración.

## Puente y verificación

`moo_forge` toma el estado real del jugador y de las entidades en cada tick del cliente. Llama mediante JNI a los motores Rust de `moo_runtime` y aplica las rotaciones o el salto en el hilo del juego. El HUD envía también su estado de menú mediante un archivo temporal por proceso para suspender ambos módulos mientras está abierto. La DLL se incluye dentro del JAR y se comprueba por SHA-256 antes de cargarla. `moo_core` contiene la lógica de Aim Assist y el JumpReset aportado para esta entrega.

En Windows, `./build.ps1` compila y prueba el motor, el puente JNI, el JAR de Forge y el launcher. La prueba de integración Java carga la DLL desde el JAR final y comprueba llamadas reales de Aim Assist y Jump Reset. **Queda pendiente la comprobación dentro de una partida Forge real.**
