# Módulos de MooClient para Lunar 1.8.9

El menú contiene 69 entradas. Cinco se ejecutan en el escritorio y 34 usan el puente. De las 34, cinco solo están disponibles en un mundo privado. Las otras 30 entradas del catálogo siguen sin implementación compatible. La lista conserva los nombres del menú.

Usa el perfil 1.8.9 estándar sin Forge. Pulsa el interruptor para activar una función y haz clic derecho en su nombre para ver sus detalles. Al entrar en un mundo, el puente comunica al HUD qué funciones reconoce. Para evitar órdenes involuntarias, los controles de juego y los marcadores arrancan apagados. Los ajustes y posiciones del HUD se conservan. Consulta la [guía de arranque](MooClient.md).

| Estado en el menú | Qué significa |
| --- | --- |
| Interruptor | El módulo está conectado. Al encenderlo se aplican las condiciones indicadas abajo. |
| `bridge off` | Falta un estado reciente del agente para el proceso del juego. Espera a entrar en el mundo. |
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
| Debug | Muestra los clics por segundo de ambos botones y la resolución. |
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
| No Hit Delay | Elimina la pausa corta después de fallar al atacar. Respeta el bloqueo del menú. |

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
| Fast Mine | Acorta la pausa entre bloques. No modifica la dureza. |
| Fast Place | Acorta la espera de uso al sostener un bloque. |
| No Use Delay | Reduce la espera para repetir el uso de comida o bebida. Mantiene la duración de consumo del juego. |

## Vista y HUD

Abre el menú con **Shift derecho** y haz **clic derecho sobre el nombre o el interruptor**. El interruptor activa el módulo y los ajustes se pueden editar aunque esté apagado. Los cambios se guardan al soltar el deslizador o al elegir una opción. La vista previa de las ventanas amplias usa datos de ejemplo. Cierra el menú para ver los marcadores reales en primera persona.

Para comprobar el dibujo sin esperar a otro jugador, activa **Block ESP** y apunta a un bloque cercano. Si aparece `visuals · switch to first person`, cambia a primera persona. Si aparece `visuals · no frames from game`, el HUD lleva más de un segundo y medio sin recibir datos. Comprueba que abriste el EXE actualizado y que el perfil cargó el agente nuevo. El aviso de cámara, entidades o bloques identifica qué parte falló. Una escena vacía también envía una señal válida.

| Entrada | Función |
| --- | --- |
| Fullbright | Ajusta el brillo entre 100 % y 1000 %. Sube el brillo temporalmente y lo restaura al abrir una pantalla, perder foco o desactivarlo. Un guardado externo durante su uso podría conservar el valor temporal. |
| Anti Debuff | Reduce entre el 10 % y el 100 % de la distorsión por náuseas sin retirar el efecto. |
| Name Tags | Ajusta tamaño del texto, fondo, color, alcance y distancia. Respeta las restricciones de nombre y el agachado. |
| Player ESP | Enmarca jugadores visibles. Permite elegir caja completa o esquinas, grosor, alcance y color. |
| Pointers | Muestra una flecha o un punto bajo cada jugador visible. Ajusta tamaño, alcance y color. |
| Item ESP | Señala objetos visibles en el suelo. Puedes mostrar caja, texto o ambos y ajustar distancia, alcance, color y grosor. |
| Indicators | Marca proyectiles visibles que se aproximan con un aviso opcional, tamaño, alcance y color. |
| Trajectories | Elige puntos o línea, tamaño y color. Estima el recorrido del arco tensado, huevos, bolas de nieve y perlas hasta un obstáculo. No calcula agua ni impactos contra entidades. |
| Block ESP | Identifica el bloque bajo la mira y su distancia. |
| Chest ESP | Marca cofres normales visibles a un máximo de 32 bloques. Comprueba que la vista alcanza una cara del cofre. No lee su contenido. |
| Ping Fix | Muestra la última latencia de la lista de jugadores cuando está disponible. No modifica la conexión. |

En **Block ESP** y **Chest ESP** puedes elegir caja, etiqueta o ambas, ocultar la distancia y ajustar grosor y color. **Chest ESP** añade un alcance ajustable. El primer color de la paleta sigue el acento del HUD. **Mod Overlay** permite ordenar la lista, limitar sus filas, elegir color e incluir los elementos del HUD. **Notifications** permite ajustar duración y color. **Ping Fix** se puede colocar a la izquierda, en el centro o a la derecha.

Los marcadores se calculan en primera persona con un límite de 48 registros por actualización. El balanceo, el efecto de daño y los shaders pueden desplazar la proyección. Las etiquetas se comparten en memoria local y se ocultan cuando el fotograma supera 300 ms.

## Solo en partida individual privada

| Entrada | Función |
| --- | --- |
| Refill | Con el inventario abierto intercambia una pila parcial de la barra por otra mayor idéntica de la mochila. |
| Inv Manager | Compacta la mochila manteniendo el orden. Necesita un hueco libre en la barra distinto de la selección actual. Si cierras el inventario entre pasos, el objeto puede quedar en ese hueco. |
| Chest Stealer | Actívalo antes de abrir un cofre normal en supervivencia. Mira el cofre al abrirlo y suelta los controles. Transfiere pilas con la acción normal de Mayús y clic mientras haya espacio libre. |
| Auto Soup | Intenta usar sopa de champiñones de la barra cuando el juego permite comer. |
| Auto Pot | A media vida o menos intenta beber una poción de curación I o II de la barra. Excluye pociones arrojadizas o modificadas. |

Para consumir, mira al aire y deja libres los controles durante medio segundo. Se intenta una vez por episodio. La intervención manual tiene prioridad. Estas cinco opciones se desarman al dejar de estar disponibles.

## Entradas sin interruptor funcional

- **Combate** — Auto Block, Backtrack, Criticals, Hit Select, Hitboxes, Knockback Delay, Knockback Displace, Lag Range, Piercing, Reach, Sprint Reset, Timer Range y Velocity.
- **Vista** — Chams, Free Look y No Hurt Cam. Para el efecto visual de daño, usa el control Hurt Cam de Lunar.
- **Movimiento** — Fast Accel, Instant Stop, Keep Sprint, No Slow y Strafe.
- **Bloques** — Block In, Clutch y Ghost Hand.
- **Jugador y utilidades** — Auto Rod, Blink, Fake Lag, Item Use Fix, No Item Release y Timer.

Las comprobaciones se realizaron con pruebas automatizadas, un juego simulado y los miembros del JAR vanilla 1.8.9. Falta confirmar esta versión en una partida real de Lunar.
