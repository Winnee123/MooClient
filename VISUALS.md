# Visuals en MooClient para Lunar 1.8.9

Con el juego y el launcher de Lunar cerrados, abre el EXE actualizado y selecciona MooClient. El ejecutable contiene el agente. Si ves **Activo · básico v5**, puedes usar Player ESP y los marcadores que admita esa partida. El protocolo 6 añade datos como salud, equipo y tipos de objetos. Para actualizar, cierra el juego, sal de Lunar desde la bandeja y pulsa **Reintentar** en MooClient.

## Dónde están los ajustes

1. Pulsa **Shift derecho** y abre **Visuals**.
2. Haz **clic derecho** en un nombre. La rueda recorre los ajustes, incluso cuando el módulo está apagado. En ventanas amplias, el recuadro izquierdo muestra un ejemplo. Al pasar el cursor sobre varios filtros de tipo cambia el ejemplo correspondiente.
3. En la paleta, el primer círculo usa el acento del HUD. El botón **#** permite escribir seis dígitos hexadecimales, por ejemplo `72C5F7`. Pulsa **Enter** para confirmar o **Esc** para cancelar.
4. En las listas separa los nombres con comas. **Ctrl+A** selecciona el contenido. Puedes usar las flechas, Inicio, Fin, Suprimir y Retroceso. Una lista vacía con el filtro exclusivo activado oculta todos los elementos de esa lista.
5. Activa el interruptor del módulo y cierra el menú. Los marcadores se muestran en primera persona y en las dos perspectivas F5 cuando el juego proporciona una cámara válida. Los interruptores del mundo vuelven a empezar apagados después de reiniciar. Los ajustes se conservan.

**GUI · Keystrokes** mantiene el acceso al editor del HUD con clic izquierdo. El clic derecho abre sus siete controles.

## Latencia y diagnóstico en Others

Abre **Others → Ping Fix** con clic derecho para ajustar el indicador de latencia en la parte inferior del HUD.

| Control | Opciones | Valor inicial |
| --- | --- | --- |
| Posición | Derecha, centro o izquierda | Derecha |
| Fondo | Mostrar u ocultar el fondo | Visible |
| Color | Acento del HUD, paleta o color hexadecimal | Acento del HUD |
| Tamaño del texto | De 11 a 20 px | 14 px |

La vista previa usa una cifra de ejemplo. En partida, Ping Fix lee la latencia de la lista de jugadores. Si llega el estado del juego y falta una medición válida, muestra **ping —**. Una lectura de **0 ms** requiere que el juego comunique ese valor. El indicador solo muestra la medición.

Activa **Others → Debug** para ver si llegan datos del juego. Su ajuste **visuals status** empieza activado. El recuento corresponde a los marcadores recibidos antes de aplicar los filtros del HUD. Si se reciben jugadores pero no ves un marco, revisa **Player ESP → bounding box**, el alcance y los filtros de lista, amigos y equipo. Consulta la [guía de diagnóstico](MODULES.md#vista-y-hud) para distinguir una escena vacía de una desconexión.

## Lectura de las etiquetas

El color de la vida pasa de rojo a verde según la proporción de salud que le queda al personaje. La distancia y la unidad de latencia usan un tono secundario. El HUD aclara los textos muy oscuros para mantener el contraste con el fondo. Los marcos conservan el color elegido.

## Comparación con el ZIP de Vape V4.21

Hay **140 controles en 13 de las 16 entradas de Visuals**. La cifra cuenta cada control de MooClient una vez, incluidos los dos accesos a controles del HUD y los ajustes propios. Un selector con varios estilos cuenta como un control. Los cuatro ajustes de Ping Fix y el de Debug pertenecen a Others y se incluyen en el [recuento general](MODULES.md#ajustes-con-clic-derecho).

| Entrada | Controles | Ajustes de MooClient | Correspondencia y límites |
| --- | ---: | --- | --- |
| Player ESP | 16 | Estilo, marco, tamaño real, grosor, color, densidad del relleno, barra de vida, nombre, nombre mostrado, fondo del nombre, alcance, filtro Anti Bot, exclusión de compañeros y amigos, prioridad, solo lista y lista de nombres. | Box y Edges dibujan el marco y sus esquinas. Wire, Round y Stick son representaciones esquemáticas. No reproducen el modelo 3D, la silueta ni una pose articulada. True size cambia el margen en pantalla. No modifica la caja de colisión. |
| Name Tags | 24 | Escala automática, tamaño, fondo, densidad, color, nombre mostrado y filtro Anti Bot. Jugadores, animales y criaturas tienen cinco controles independientes por grupo para activación, salud, distancia, efectos y alcance. Para jugadores también hay equipo y aviso de Fuerza. | El nombre debe estar autorizado por el juego. Solo se muestran los datos que se reciben. El equipo se resume en texto. STR indica Fuerza con partículas visibles. Quedan fuera la estimación de daño relativo y Calculate Effects. Límite de 64 bloques. |
| GUI · Keystrokes | 7 | Mostrar teclas, WASD o flechas, texto o iconos de ratón, barra espaciadora, solo CPS, color de texto y fondo de pulsación. | Las cuatro opciones de Keystrokes están presentes. Solo CPS tiene prioridad sobre el estilo de los botones. |
| Item ESP | 10 | Caja, etiqueta o ambas, distancia, agrupación, escala automática, tamaño de texto, filtro de objetos permitidos, lista, grosor, alcance y color. | Agrupa objetos iguales y cercanos en pantalla. Acepta nombres de las etiquetas o ID numéricos, por ejemplo `260, 264`. |
| Block ESP | 8 | Modo de dibujo, distancia, grosor, color del borde, densidad y color de relleno, alcance y línea. | Se basa en Block Overlay. Marca el bloque bajo la mira hasta seis bloques. No hace una búsqueda de minerales ni clasifica cuevas. |
| Chest ESP | 19 | Modo, distancia, grosor, alcance, resaltado de tapas abiertas y siete pares de interruptor y color. | De Storage ESP se incluyen cofres, cofres trampa, cofres de Ender, tolvas, hornos, dispensadores y soltadores. Algunos bloques solo aparecen al apuntarlos si no están en la lista de contenedores renderizados. Las cajas de shulker no existen en 1.8.9. No se consulta el contenido. |
| Pointers | 7 | Punto o flecha, tamaño, separación, distancia, atenuación, alcance y color. | Adaptación de Arrows. La separación se mide respecto al marcador visible. |
| Indicators | 14 | Tipo de aviso, etiqueta, distancia, tamaño, separación, alcance, dos colores y seis filtros individuales de proyectil. | Always, Threat y Hit Only corresponden a visible, acercamiento y posible impacto. La clasificación estima la trayectoria inmediata. Perlas, pociones y bolas de fuego usan el color especial. Los otros filtros son flechas, huevos y bolas de nieve. |
| Trajectories | 6 | Puntos o línea, simulación del arco a plena carga, tamaño y colores de trayectoria, inicio e impacto. | El arco sin tensar solo muestra una previsión. También se representan huevos, bolas de nieve y perlas. El punto final requiere un impacto con un bloque. No calcula agua ni impactos contra entidades. |
| Fullbright | 2 | Brillo de 100 a 1000 % y transición de 0 a 2000 ms. | Usa gamma. Cero aplica el cambio al instante. El modo Night Vision no está disponible. Al cerrar el agente se restaura el brillo anterior si el ajuste sigue bajo su control. |
| Anti Debuff | 1 | Reducción de la distorsión por náuseas del 10 al 100 %. | No elimina ceguera, lentitud ni efectos de estado. |
| Mod Overlay | 20 | Orden, entradas del HUD, marca de agua, límite de filas, modo de color, color, fondo, sombra, suavizado, animación, clic para desactivar, activar escala, porcentaje, sufijo, activar filtro, lista oculta, añadir texto, texto, activar color propio y color del texto. | Adaptación de Text GUI. El orden admite predeterminado, alfabético o longitud. La escala va del 50 al 200 %. El color por módulo usa su categoría. El clic para desactivar funciona en el editor del HUD. Arrastra desde el margen izquierdo. |
| Notifications | 6 | Duración, tamaño de texto, fondo, sombra y colores de texto y borde. | Son ajustes de los avisos locales de MooClient. |

## Límites de esta versión

- **Chams**, **Free Look** y **No Hurt Cam** siguen sin control funcional en MooClient. El HUD externo no recolorea modelos, no controla una cámara independiente ni modifica la animación de daño. En consecuencia, no hay opciones para colores de Chams, activación, perspectiva, posición inicial o sensibilidad de Free Look. Para el último efecto se puede usar Hurt Cam de Lunar.
- Los filtros de Anti Bot y Friends usan la clasificación local cuando esos módulos están activos. En Player ESP, **friends or listed players only** incluye amigos y nombres de la lista. **listed players only** exige que el nombre aparezca en ella.
- El HUD solo recibe muestras de elementos visibles. Se excluyen las entidades invisibles, las que están fuera de la pantalla y las ocultas por bloques. Los fondos con densidad variable usan una trama de puntos. La cámara, el balanceo y los shaders pueden desplazar la proyección.
- Si no aparece ningún marcador, activa **Others → Debug** y **Block ESP**, cierra el menú y apunta a un bloque cercano en primera persona. La [guía de módulos](MODULES.md#vista-y-hud) explica los avisos. Se probaron la partida simulada, la composición de la ventana de Windows y la geometría de un marcador recibido a 1280 × 720. Falta confirmar la presentación final sobre Lunar real.
