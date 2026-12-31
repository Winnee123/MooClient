# MooClient · HUD y módulos para Minecraft 1.8.9

## Abrir y mover el HUD

1. Abre **MooClient.exe**, inicia sesión y pulsa **MooClient**. Mantén la aplicación abierta. Vuelve a pulsar la misma opción para detener el HUD.
2. En la ventana de Minecraft o Lunar, pulsa **Shift derecho**. Usa el modo ventana o ventana sin bordes. Si el juego retiene el ratón, abre primero el menú de pausa de Minecraft.
3. En **HUD → Editar HUD**, arrastra Keystrokes, Watermark, ArrayList, Debug o Notifications. Solo aparecen los elementos activados. Suelta el botón para guardar y pulsa **Esc** para volver. Con **Restablecer posiciones** recuperas los anclajes originales.
4. En **Others**, pulsa el nombre del perfil para pasar al siguiente. **Importar** aplica las activaciones compatibles del perfil de Slinky y los CPS redondeados entre 1 y 25. Conserva las posiciones, Keystrokes y los ajustes ausentes. Los perfiles de origen se abren en modo lectura.

La configuración propia se guarda en `%APPDATA%\MooClient\config.json`. Es posible importar módulos que se habilitarán al conectar Forge. Comprueba los interruptores antes de jugar. Las teclas asignadas y los parámetros avanzados de Slinky no se importan.

## Qué significa cada estado

El menú contiene los 67 nombres del catálogo. Hay 49 interruptores implementados, un acceso al HUD y 17 entradas pendientes. La cabecera cuenta solo los interruptores disponibles en la sesión actual.

| Entorno | Disponibles | Cómo reconocerlo |
| --- | ---: | --- |
| Local | 4 | Auto Clicker, Mod Overlay, Notifications y Debug. También funcionan el HUD y su editor. |
| Forge 1.8.9 | 41 | El cliente ha reconocido el complemento. Los módulos del juego se pausan con el menú abierto y al perder el foco. |
| Individual | 49 | Dentro de un mundo individual sin abrir a LAN se suman ocho opciones. |

**Forge** en una fila indica que falta conectar el complemento. **Solo** indica que se necesita un mundo individual privado. **N/D** indica que el módulo carece de implementación. Las filas sin interruptor no activan efectos ni se presentan como módulos activos.

## Conectar el complemento

El ejecutable lleva el JAR de MooClient integrado. **Others → Instalar complemento para Forge 1.8.9** copia el archivo a `%APPDATA%\.minecraft\mods\1.8.9\MooClient-1.8.9.jar`. Respeta una versión distinta si ya existe en ese destino. Si usas otra carpeta de juego, el JAR independiente va en la carpeta de mods de esa instancia.

El botón instala únicamente el complemento. Para cargarlo, inicia Minecraft con [Forge 1.8.9, compilación 2318](https://files.minecraftforge.net/net/minecraftforge/forge/index_1.8.9.html) después de instalar el JAR. Si MooClient abre Lunar por defecto, puedes abrir primero la instancia de Forge desde tu launcher y después seleccionar MooClient. El perfil de Lunar con OptiFine no proporciona la conexión de Forge de esta versión. [Guía de carga de mods de Lunar](https://www.lunarclient.com/news/troubleshooting-mod-loading-guide).

## Controles y alcance

- **Combat** incluye Auto Clicker con control de CPS, Aim Assist, Auto Block, Auto Weapon, Weapons, Criticals, Hit Select y Sprint Reset. Mantén ataque para la asistencia de mira y los clics. Hit Select tiene prioridad sobre la repetición de clics al apuntar a un jugador. Weapons incluye hachas en Auto Weapon. Criticals prepara el golpe con un salto normal.
- **Visuals** incluye el acceso GUI, Mod Overlay, Notifications, Anti Debuff, No Hurt Cam, Free Look, Name Tags, Player ESP, Item ESP, Chest ESP, Block ESP, Indicators, Pointers y Trajectories. Mantén **Alt izquierdo** para Free Look. Los resaltados usan visibilidad normal. Block ESP marca el bloque apuntado. Anti Debuff reduce la distorsión de náusea. Las trayectorias terminan en el primer bloque y no simulan todas las colisiones con entidades.
- **Move** incluye Sprint, Safe Walk, Inv Walk, Null Move, Keep Sprint y No Jump Delay. Safe Walk se agacha ante un borde. Inv Walk funciona en el inventario del jugador.
- **Block** incluye Auto Tool, Bridge Assist y Fast Place. Usa un bloque en la mano y el botón de uso para construir. Auto Tool selecciona una herramienta de la barra al minar.
- **Player** incluye Auto Pot, Auto Rod, Auto Soup, Inv Manager y Refill. Los consumibles deben estar en la barra. Se requieren dos corazones de daño y hambre para la sopa. Las pociones arrojadizas requieren mirar al suelo. Para la caña, pulsa ataque con espada mirando a un objetivo. Inv Manager reorganiza la barra al abrir el inventario.
- **Others** incluye Debug, Anti Bot, Chest Stealer, Friends, Ping Fix y Teams. El botón central marca o desmarca a un amigo durante la sesión. Ping Fix usa el valor de latencia del juego. Chest Stealer mueve pilas de cofres comunes con espacio disponible, sin cerrarlos.
- **Solo en mundo individual privado** se añaden Velocity, Fast Accel, Instant Stop, No Slow, Strafe, Fast Mine, Block In y Clutch. Velocity amortigua el impulso horizontal al empezar el daño. Para Block In, mantén **B** sin asignar, quieto sobre el suelo y con un bloque común en la mano. Clutch intenta apoyar un bloque durante una caída junto a una pared. Ambos requieren una cara visible y espacio libre.

**Pendientes** · Backtrack, Hitboxes, Knockback Delay, Knockback Displace, Lag Range, Piercing, Reach, Timer Range, Chams, Ghost Hand, Blink, Fake Lag, Item Use Fix, No Hit Delay, No Item Release, No Use Delay y Timer.

## Verificación

El código implementa comportamientos propios a partir del catálogo y de los perfiles locales. Las pruebas automatizadas cubren el estado del panel, el dibujo en memoria, el arrastre, la persistencia, los cinco perfiles locales, la comunicación Rust–Java y cálculos del complemento. No se ha validado una partida real ni se garantiza equivalencia exacta con Slinky.
