# Módulos de MooClient para Lunar 1.8.9

De las **69 entradas** del menú, **40 tienen una función implementada**. Cinco se ejecutan en el escritorio y 35 usan el puente. Seis de estas últimas requieren una partida individual sin LAN. Las [29 entradas restantes](#entradas-sin-interruptor-funcional) siguen sin implementación compatible.

| Pestaña | Implementadas | Solo en partida privada | Sin implementar |
| --- | ---: | ---: | ---: |
| Combat | 4 de 17 | 0 | 13 |
| Visuals | 13 de 16 | 0 | 3 |
| Move | 6 de 11 | 0 | 5 |
| Block | 4 de 7 | 0 | 3 |
| Player | 6 de 9 | 4 | 3 |
| Others | 7 de 9 | 2 | 2 |

La columna de partida privada cuenta un subconjunto de las implementadas. La pestaña HUD abre el editor y queda fuera del catálogo de módulos.

Usa el perfil 1.8.9 estándar sin Forge. Pulsa el interruptor para activar una función y haz clic derecho en su nombre para ver sus detalles. Al entrar en un mundo, el puente comunica al HUD qué funciones reconoce. Para evitar órdenes involuntarias, los controles de juego y los marcadores arrancan apagados. Los ajustes y posiciones del HUD se conservan. Consulta la [guía de arranque](MooClient.md).

## Ajustes con clic derecho

Los botones inferiores se aplican al módulo abierto. **Pin to top** fija la fila arriba en su pestaña. **In HUD list** permite que el nombre aparezca en la lista de activos, respetando los filtros globales. **Notify** permite los avisos al cambiar el interruptor si Notifications está activo. **Reset** devuelve los ajustes del módulo a sus valores iniciales y mantiene su posición en favoritos. Los botones se omiten cuando la acción no corresponde, como añadir la propia lista al HUD.

Hay **175 controles en 37 módulos** que usan el mismo panel de ajustes. Incluyen 140 controles de [Visuals](VISUALS.md), cuatro de Ping Fix, uno de Debug, uno de Timer, cuatro límites de espera y **25 ajustes nuevos en 17 módulos**. Aim Assist, Auto Clicker y Jump Reset tienen paneles propios y se cuentan aparte.

Los 25 ajustes nuevos se encuentran en estas pestañas. Si instalaste un agente anterior, actualiza también el perfil de Lunar para que el juego aplique las preferencias nuevas. La vista previa del HUD usa datos de ejemplo.

| Pestaña | Módulos con ajustes nuevos | Controles |
| --- | --- | ---: |
| Combat | Auto Weapon y Weapons | 4 |
| Move | Inv Walk, No Jump Delay, Null Move, Safe Walk y Sprint | 9 |
| Block | Auto Tool y Bridge Assist | 3 |
| Player | Auto Pot, Auto Soup, Inv Manager y Refill | 4 |
| Others | Anti Bot, Chest Stealer, Friends y Teams | 5 |

En **Others → Ping Fix** también se añadieron fondo, color y tamaño del texto al selector de posición.

## Estados de conexión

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
| `pending` | Falta la implementación de esa entrada. Reiniciar Lunar no la habilita. |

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
| Auto Weapon | Selecciona una espada de la barra al atacar a un jugador. Permite elegir la durabilidad mínima y si se vuelve a la ranura anterior al soltar el botón. |
| Weapons | Con el filtro activo, elige si Aim Assist admite espadas y hachas. Ambas opciones empiezan activadas. Si las apagas las dos, el filtro bloquea la asistencia con cualquier objeto. |
| Teams | Excluye compañeros al seleccionar un objetivo o un arma. Activa **require both teams** para exigir un equipo conocido para ambos jugadores. Esta opción empieza apagada. |
| Friends | Pulsa la tecla de recoger bloque sobre un jugador para añadirlo o quitarlo. El filtro lo excluye de Aim Assist y Auto Weapon. Puedes bloquear la edición de la lista y ocultar los avisos de cambios. Por defecto la lista es editable y los avisos están activos. La lista se borra al salir del mundo. |
| Anti Bot | Excluye entradas sin identificador válido o con menos ticks que la edad mínima elegida. El rango es de 20 a 200 ticks y empieza en 20. No identifica todos los bots. |
| No Hit Delay | Limita la pausa después de fallar al atacar. El clic derecho ajusta el límite de 0 a 10 ticks. |

## Movimiento y bloques

| Entrada | Función |
| --- | --- |
| Sprint | Comienza al avanzar en el suelo. En supervivencia puedes exigir entre 7 y 20 puntos de comida, con 7 de inicio. Si el juego cancela el sprint, suelta y vuelve a pulsar avanzar. |
| No Jump Delay | Al mantener salto en el suelo, limita la espera restante a entre 0 y 9 ticks. Empieza en 0 y nunca genera un salto por sí solo. |
| Safe Walk | Agacha al jugador cerca de un borde. Permite activar por separado avance, retroceso y desplazamiento lateral. Las tres direcciones empiezan activadas. Las diagonales se rigen por avance o retroceso. |
| Bridge Assist | Protege al retroceder mientras usas un bloque. Puedes excluir las diagonales, incluidas de inicio. Si Safe Walk ya cubre esa dirección, tiene prioridad. |
| Inv Walk | Permite moverse en el inventario de supervivencia con controles separados para avanzar y retroceder o moverse de lado. Ambos empiezan activos. Se excluyen el chat y otros contenedores. |
| Null Move | Al pulsar direcciones opuestas, prioriza la más reciente si se conoce el orden. Elige por separado el eje de avance y el lateral. Ambos empiezan activos. |
| Auto Tool | Elige una herramienta de la barra según el bloque que estés minando. Permite ajustar la durabilidad mínima y si se vuelve a la ranura anterior al soltar el botón. |
| Fast Mine | Limita la pausa entre bloques a 1–5 ticks. Mantiene la dureza original. |
| Fast Place | Limita la espera al sostener bloques a 1–4 ticks. Ignora pilas vacías. |
| No Use Delay | Limita la espera de repetición a 0–4 ticks para comida o bebida. Mantiene la duración de consumo. |

**Auto Tool y Auto Weapon** tienen preferencias independientes. La durabilidad mínima va de 2 a 100 usos restantes y empieza en 2. Los objetos que no se desgastan quedan exentos. Con **restore slot on release** activo, el módulo vuelve a la ranura anterior al soltar el botón. Desactívalo para conservar el objeto elegido. Al perder el foco, desactivar el módulo o salir del mundo, se restaura la selección temporal. Si cambias de ranura manualmente, se respeta tu elección.

Los límites de espera se ajustan con clic derecho. Un valor alto conserva más de la espera normal. Ningún límite alarga una espera que ya sea menor. Safe Walk y Bridge Assist sueltan la tecla al perder el estado del jugador.

## Vista y HUD

**Activo · básico v5** permite usar Player ESP cuando la partida lo admite. **Activo · anterior v6** mantiene los [marcadores detallados](VISUALS.md). El puente 7 aplica también los 25 ajustes de movimiento, inventario, herramientas y filtros. Si usas una versión anterior, los valores se guardan para el siguiente inicio con el puente actualizado.

Abre el menú con **Shift derecho** y haz **clic derecho sobre el nombre o el interruptor**. El interruptor activa el módulo y los ajustes se pueden editar aunque esté apagado. Los cambios se guardan al soltar el deslizador o al elegir una opción. La vista previa de las ventanas amplias usa datos de ejemplo. Cierra el menú para ver los marcadores reales en primera persona.

Para comprobar el dibujo, activa **Block ESP** y **Others → Debug**. Cierra el menú, mantén Lunar en primer plano y apunta a un bloque cercano. Con un bloque visible bajo la mira, Debug debería indicar `blocks 1`. Si ves `camera`, cambia a primera persona. Las dos perspectivas de F5 requieren una muestra reciente de la cámara del juego.

| Estado de Debug | Qué comprobar |
| --- | --- |
| `visuals off` | Activa un marcador y cierra el menú de MooClient. El HUD suspende la lectura al perder el foco. |
| `no signal` | Todavía no se recibe una muestra reciente. Si persiste, comprueba el EXE y el perfil usado al iniciar Lunar. |
| `ok · empty scene` | Llegan muestras, pero en ese momento el juego no ha comunicado objetivos visibles. |
| `ok · players 1 · blocks 0 · other 0` | Llegó un jugador. El recuento es anterior a los filtros de distancia, selección y estilo del HUD. |

En **Others → Ping Fix**, el clic derecho permite ajustar posición, fondo, color y tamaño del texto. La cifra corresponde a la última latencia de la lista de jugadores. Aparece **ping —** cuando el HUD recibe datos pero falta la latencia. Un valor de 0 ms solo aparece cuando lo comunica el juego. El módulo no modifica la conexión.

La [guía de Visuals](VISUALS.md) detalla los 140 controles de 13 entradas, su relación con Vape V4.21 y las limitaciones de cada módulo. La opción **GUI · Keystrokes** abre el HUD con clic izquierdo y sus ajustes con clic derecho.

En los ajustes de color, el primer círculo sigue el acento del HUD. Pulsa **#** para introducir un color RGB. Para los campos de lista separa las entradas con comas. Confirma con **Enter** o cancela con **Esc**.

Los marcadores admiten hasta 48 registros por actualización. La selección reparte el espacio entre categorías y da prioridad a los objetos cercanos. El balanceo, el efecto de daño y los shaders pueden desplazar la proyección. Las etiquetas se comparten en memoria local y se ocultan cuando el fotograma supera 300 ms.

## Solo en partida individual privada

Los cuatro módulos privados de **Player** son Refill, Inv Manager, Auto Soup y Auto Pot. En **Others**, Chest Stealer y Timer también requieren una partida individual sin LAN. Los ajustes se pueden consultar antes de entrar al mundo.

| Entrada | Función |
| --- | --- |
| Refill | Con el inventario abierto, intercambia una pila parcial de la barra por otra mayor del mismo tipo. El umbral de 1 a 100 % se aplica a la capacidad de la pila de la barra. Con el valor inicial de 100 % puede rellenar cualquier pila parcial. |
| Inv Manager | Compacta las primeras 1, 2 o 3 filas de la mochila conservando el orden. Empieza con las tres. Necesita una ranura libre en la barra distinta de la selección actual. Si interrumpes la operación entre pasos, el objeto puede quedar en esa ranura. |
| Chest Stealer | Actívalo antes de abrir un cofre normal en supervivencia. Mantén la mira en el cofre y suelta los controles. Transfiere pilas con Mayús y clic mientras haya espacio. El intervalo se ajusta entre 250 y 1500 ms y empieza en 250 ms. Si se pierde el foco, hay que volver a abrir el cofre. |
| Auto Soup | Intenta comer sopa de champiñones cuando el juego lo permite. Busca en las nueve ranuras de la barra. Activa **selected slot only** para limitarlo a la ranura seleccionada. |
| Auto Pot | Intenta beber una poción de curación I o II al alcanzar el umbral de vida o bajar de él. Se ajusta entre 1 y 50 % de la vida máxima y empieza en 50 %. Excluye pociones arrojadizas o modificadas. |
| Timer | Ajusta el reloj del cliente entre 25 y 200 %. El valor inicial de 100 % conserva la velocidad normal. El servidor integrado mantiene su ritmo. Se restaura el valor propio al pausar, salir o apagar el módulo. |

Refill e Inv Manager esperan a que el inventario esté en primer plano y los controles estén libres. Para consumir, mira al aire y deja libres los controles durante medio segundo. Se intenta una vez por episodio de hambre o vida baja. La intervención manual tiene prioridad. Los seis módulos se desactivan al dejar de estar disponibles.

## Entradas sin interruptor funcional

Las siguientes entradas siguen sin implementación. No Hurt Cam puede aparecer como `unavailable` porque tiene un identificador reservado en el puente. Las demás aparecen como `pending`.

- **Combate** — Auto Block, Backtrack, Criticals, Hit Select, Hitboxes, Knockback Delay, Knockback Displace, Lag Range, Piercing, Reach, Sprint Reset, Timer Range y Velocity.
- **Vista** — Chams, Free Look y No Hurt Cam. Para el efecto visual de daño, usa el control Hurt Cam de Lunar.
- **Movimiento** — Fast Accel, Instant Stop, Keep Sprint, No Slow y Strafe.
- **Bloques** — Block In, Clutch y Ghost Hand.
- **Player** — Auto Rod, Item Use Fix y No Item Release.
- **Others** — Blink y Fake Lag.

Las comprobaciones se realizaron con pruebas automatizadas, un juego simulado y los miembros del JAR vanilla 1.8.9. Falta confirmar esta versión en una partida real de Lunar.
