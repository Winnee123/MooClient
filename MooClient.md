# MooClient · Minecraft 1.8.9

## Uso actual

Abre `MooClient.exe`, inicia sesión y selecciona **MooClient**. El launcher inicia el HUD local. Dentro de la ventana de Minecraft, **Shift derecho** abre el ClickGUI. La configuración del HUD y los módulos se guarda en `%APPDATA%\MooClient\config.json`.

## Navegación del menú

Elige una categoría en la barra superior. Haz **clic derecho** sobre un módulo para abrir sus ajustes. Usa la flecha de regreso, **Esc** o un segundo clic derecho dentro de los ajustes para volver a la misma posición de la lista. La **×** cierra todo el menú. Un clic izquierdo sobre un interruptor activa o desactiva el módulo.

El aro de la vaca muestra el valor configurado. En `range`, el punto claro marca el mínimo y el rosa marca el máximo. Si los límites coinciden, se ve un solo punto. En `fixed` y al ajustar el campo de visión, el aro sigue la posición de la barra. En ventanas pequeñas, el título y las pestañas permanecen visibles mientras recorres las opciones con la rueda.

- En **combat → auto clicker → clicking** puedes elegir `hold` o `toggle`, asignar una tecla y configurar los CPS fijos o un rango.
- En **rhythm** puedes elegir el patrón `regular` o `jitter` y ajustar `randomize` y `simulate fatigue`.
- En **combat → aim assist** cada modo (`normal`, `silent` y `human`) conserva sus valores y muestra los controles correspondientes. El indicador `pending` señala que la integración con el juego sigue pendiente.

Los cambios se guardan automáticamente. Al arrastrar una barra, se guarda el valor cuando sueltas el botón izquierdo.

## Estado de Aim Assist

La selección de objetivos y el cálculo de rotaciones están implementados en Rust en `moo_core/src/aim_assist.rs`. **Aim Assist aún no mueve la mira en Minecraft o Lunar.** El ejecutable actual inicia un HUD Win32 y no tiene un adaptador propio que lea las entidades y las rotaciones de la JVM. Por ello su interruptor se muestra pendiente; sus opciones pueden prepararse y guardarse, pero no se presentan como un módulo activo.

**No Hit Delay** ya aparece en Player y **No Jump Delay** en Move. Ambos se muestran pendientes: el primero necesita controlar el contador que Minecraft 1.8.9 aplica tras fallar un ataque; el segundo necesita acceder al contador entre saltos del jugador. La versión anterior mostraba No Jump Delay como activable aunque no ejecutaba código en el juego. El HUD local no puede modificar esos contadores con pulsos de teclado o ratón.

Para conectarlo, un adaptador dentro del cliente de juego debe enviar cada tick al motor el jugador, los objetivos visibles y elegibles, el foco, el estado de ataque y un tiempo monotónico. Debe aplicar `SalidaAim::Camara` en el hilo de juego para Normal y Human. Silent necesita además integrar `SalidaAim::Servidor` con los paquetes de movimiento. El adaptador debe suspender el módulo al perder el foco, abrir un menú, desactivarlo o cerrar el cliente.

`moo_core` es una biblioteca Rust `rlib` enlazada dentro de `MooClient.exe`, no una DLL cargada en Minecraft. El launcher no incluye una DLL propia de MooClient conectada a la JVM; `modules/libslinky.dll` corresponde a la opción separada Slinky y no forma parte de Aim Assist de MooClient. El método local `SendInput` tampoco permite saber si la mira está sobre un bloque, si hay inventario abierto o qué arma sostiene el jugador. Por eso **Allow breaking blocks**, las condiciones de inventario y arma, y los filtros de entidades no aparecen como opciones activas: con el método actual no tendrían efecto fiable.

## Comprobación

Las pruebas de `moo_core` verifican persistencia, selección del panel y cálculo de los tres modos. Aún falta comprobar el comportamiento de Aim Assist en una partida real después de integrar el adaptador del juego.
