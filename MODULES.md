# Módulos de MooClient para Lunar 1.8.9

El menú contiene 69 entradas. Cinco se ejecutan en el escritorio y 35 usan el puente. De las 35, seis solo están disponibles en un mundo privado. Las otras 29 entradas del catálogo siguen sin implementación compatible. La lista conserva los nombres del menú.

Usa el perfil 1.8.9 estándar sin Forge. Pulsa el interruptor para activar una función y haz clic derecho en su nombre para ver sus detalles. Al entrar en un mundo, el puente comunica al HUD qué funciones reconoce. Para evitar órdenes involuntarias, los controles de juego y los marcadores arrancan apagados. Los ajustes y posiciones del HUD se conservan. Consulta la [guía de arranque](MooClient.md).

| Estado en el menú | Qué significa |
| --- | --- |
| Interruptor | El módulo está conectado. Al encenderlo se aplican las condiciones indicadas abajo. |
| `bridge off` | Falta un estado reciente del agente para el proceso del juego. Espera a entrar en el mundo. |
| `starting` o `join world` | El agente está arrancando o espera que entres en un mundo. |
| `stale` o `stopped` | El agente dejó de actualizar el estado o se cerró. |
| `bridge error` o `check bridge` | El agente comunicó un fallo o el HUD no puede interpretar su estado. Si persiste, cierra el juego, sal de Lunar desde la bandeja y pulsa **Reintentar** en MooClient. |
| `update` | El juego tiene un agente anterior. Cierra Lunar y su launcher desde la bandeja y arranca el EXE actualizado. |
| `local only` | Requiere una partida individual compatible sin LAN. |
| `unavailable` | Esta versión del juego no ofrece los controles que requiere la función. |
| `pending` | El cliente independiente carece de implementación. |

## Escritorio

| Entrada | Función |
| --- | --- |
| GUI | Abre el editor de los elementos del HUD. |
| Mod Overlay | Muestra la lista de módulos encendidos. |
| Notifications | Avisa al cambiar interruptores, también con la tecla de Auto Clicker. |
| Debug | Muestra los clics por segundo, resolución y estado de Visuals. El clic derecho permite ocultar el recuento de marcadores. |
| Auto Clicker | Funciona al mantener el botón izquierdo o al alternar con la tecla asignada. Al perder el foco se cancela la entrada pendiente. |

## Combate y selección

| Entrada | Función |
| --- | --- |
| Aim Assist | Normal y Human corrigen gradualmente al atacar. Silent gira la cámara de forma visible e inmediata. La corrección cesa al apuntar directamente a un jugador. |
| Jump Reset | Intenta un salto al recibir daño en el suelo. Respeta Chance, Accuracy y las esperas. No deshace un empuje ya aplicado. |
| Auto Weapon | Selecciona una espada en la barra al atacar a un jugador. Al soltar restaura la selección salvo que hayas cambiado de ranura. |
| Weapons | Limita Aim Assist a espada y hacha. |
| Teams | Aplica la comprobación de equipo a la selección de arma y de objetivo. La protección básica de equipo de Aim Assist sigue activa. |
| Friends | Pulsa la tecla de recoger bloque sobre un jugador para añadirlo o quitarlo. Se excluye de Aim Assist y Auto Weapon mientras esté activo el filtro. La lista se borra al salir del mundo. |
| Anti Bot | Excluye entradas sin identificador válido o con menos de 20 ticks. No identifica todos los bots. |
| No Hit Delay | Limita la pausa después de fallar al atacar. El clic derecho ajusta el límite de 0 a 10 ticks. |

## Movimiento y bloques

| Entrada | Función |
| --- | --- |
| Sprint | Comienza al avanzar en el suelo en condiciones normales. Respeta la cancelación del juego. Si se interrumpe, suelta y vuelve a pulsar avanzar. |
| No Jump Delay | Reduce la espera local mientras mantienes salto en el suelo. |
| Safe Walk | Activa agacharse al caminar hacia un borde. |
| Bridge Assist | Aplica la protección de borde al retroceder usando bloques. Safe Walk cubre más direcciones y tiene prioridad. |
| Inv Walk | Lee las teclas de dirección en el inventario de supervivencia. No se aplica al chat ni a otros contenedores. |
| Null Move | Entre direcciones opuestas, prioriza la pulsación más reciente si se conoce el orden. |
| Auto Tool | Selecciona una herramienta de la barra al minar y respeta los cambios de ranura manuales. |
| Fast Mine | Limita la pausa entre bloques a 1–5 ticks. Mantiene la dureza original. |
| Fast Place | Limita la espera al sostener bloques a 1–4 ticks. Ignora pilas vacías. |
| No Use Delay | Limita la espera de repetición a 0–4 ticks para comida o bebida. Mantiene la duración de consumo. |

Los cuatro límites se ajustan con clic derecho. Un valor alto conserva más de la espera normal. Ningún límite alarga una espera que ya sea menor. Auto Tool respeta la selección manual al cambiar de bloque. Safe Walk y Bridge Assist sueltan la tecla si se pierde el estado del jugador.

## Vista y HUD

**Activo · básico v5** permite usar Player ESP cuando la partida lo admite. El protocolo 6 añade información a los marcadores. Consulta los [ajustes de Visuals](VISUALS.md).

Abre el menú con **Shift derecho** y haz **clic derecho sobre el nombre o el interruptor**. El interruptor activa el módulo y los ajustes se pueden editar aunque esté apagado. Los cambios se guardan al soltar el deslizador o al elegir una opción. La vista previa de las ventanas amplias usa datos de ejemplo. Cierra el menú para ver los marcadores reales en primera persona.

Para comprobar el dibujo, activa **Block ESP** y **Others → Debug**. Cierra el menú, mantén Lunar en primer plano y apunta a un bloque cercano. Con un bloque visible bajo la mira, Debug debería indicar `blocks 1`. Si ves `camera`, cambia a primera persona. Las dos perspectivas de F5 requieren una muestra reciente de la cámara del juego.

| Estado de Debug | Qué comprobar |
| --- | --- |
| `visuals off` | Activa un marcador y cierra el menú de MooClient. El HUD suspende la lectura al perder el foco. |
| `no signal` | Todavía no se recibe una muestra reciente. Si persiste, comprueba el EXE y el perfil usado al iniciar Lunar. |
| `ok · empty scene` | Llegan muestras, pero en ese momento el juego no ha comunicado objetivos visibles. |
| `ok · players 1 · blocks 0 · other 0` | Llegó un jugador. El recuento es anterior a los filtros de distancia, selección y estilo del HUD. |

Ping Fix muestra **ping —** cuando el HUD recibe datos pero falta la latencia. Un valor de 0 ms solo aparece cuando lo comunica el juego.

La [guía de Visuals](VISUALS.md) detalla los 140 controles de 13 entradas, su relación con Vape V4.21 y las limitaciones de cada módulo. La opción **GUI · Keystrokes** abre el HUD con clic izquierdo y sus ajustes con clic derecho. **Ping Fix** sigue en **Others** con las posiciones izquierda, centro y derecha.

En los ajustes de color, el primer círculo sigue el acento del HUD. Pulsa **#** para introducir un color RGB. Para los campos de lista separa las entradas con comas. Confirma con **Enter** o cancela con **Esc**.

Los marcadores admiten hasta 48 registros por actualización. La selección reparte el espacio entre categorías y da prioridad a los objetos cercanos. El balanceo, el efecto de daño y los shaders pueden desplazar la proyección. Las etiquetas se comparten en memoria local y se ocultan cuando el fotograma supera 300 ms.

## Solo en partida individual privada

| Entrada | Función |
| --- | --- |
| Refill | Con el inventario abierto intercambia una pila parcial de la barra por otra mayor idéntica de la mochila. |
| Inv Manager | Compacta la mochila manteniendo el orden. Necesita un hueco libre en la barra distinto de la selección actual. Si cierras el inventario entre pasos, el objeto puede quedar en ese hueco. |
| Chest Stealer | Actívalo antes de abrir un cofre normal en supervivencia. Mira el cofre al abrirlo y suelta los controles. Transfiere pilas con la acción normal de Mayús y clic mientras haya espacio libre. |
| Auto Soup | Intenta usar sopa de champiñones de la barra cuando el juego permite comer. |
| Auto Pot | A media vida o menos intenta beber una poción de curación I o II de la barra. Excluye pociones arrojadizas o modificadas. |
| Timer | Ajusta el reloj del cliente entre 25 y 200 %. El valor inicial de 100 % conserva la velocidad normal. El servidor integrado mantiene su ritmo. Se restaura el valor propio al pausar, salir o apagar el módulo. |

Para consumir, mira al aire y deja libres los controles durante medio segundo. Se intenta una vez por episodio. La intervención manual tiene prioridad. Estas seis opciones se desarman al dejar de estar disponibles.

## Entradas sin interruptor funcional

- **Combate** — Auto Block, Backtrack, Criticals, Hit Select, Hitboxes, Knockback Delay, Knockback Displace, Lag Range, Piercing, Reach, Sprint Reset, Timer Range y Velocity.
- **Vista** — Chams, Free Look y No Hurt Cam. Para el efecto visual de daño, usa el control Hurt Cam de Lunar.
- **Movimiento** — Fast Accel, Instant Stop, Keep Sprint, No Slow y Strafe.
- **Bloques** — Block In, Clutch y Ghost Hand.
- **Jugador y utilidades** — Auto Rod, Blink, Fake Lag, Item Use Fix y No Item Release.

Las comprobaciones se realizaron con pruebas automatizadas, un juego simulado y los miembros del JAR vanilla 1.8.9. Falta confirmar esta versión en una partida real de Lunar.
