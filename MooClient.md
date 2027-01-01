# MooClient · Minecraft 1.8.9

## Arquitectura independiente

`MooClient.exe` contiene el HUD y un agente Java de arranque. El agente incluye
`moo_runtime.dll` y usa JNI para enviar al motor Rust el estado del juego. El
agente lee las entidades y aplica los deltas de cámara o el salto en el hilo
del juego. Esta ruta no carga `libslinky.dll` ni utiliza Forge.

```text
MooClient.exe / HUD ── config.json ─────► agente Java al inicio de Lunar
                    └─ session.status ──►   │
                                            │ estado por tick / JNI
                                            ▼
                                     moo_runtime.dll
                                            │ Aim Assist / Jump Reset
                                            ▼
                                     cámara y salto del juego
```

`moo_agent` resuelve los miembros de Minecraft 1.8.9 por reflexión en la JVM
iniciada por Lunar. Al seleccionar MooClient con Lunar cerrado, el EXE extrae
el agente, añade su argumento `-javaagent` a un perfil estándar Lunar 1.8.9 sin
Forge e intenta abrir ese perfil. Si el enlace no abre Lunar, abre el launcher y pulsa Jugar
en el perfil 1.8.9 estándar. Para instalarlo deben estar cerrados el juego y
el launcher de Lunar: una sesión ya abierta no puede cargar el agente a
posteriori.

Si ya hay una partida abierta, MooClient inicia el HUD sin tocar el perfil ni
relanzar Lunar. Para actualizar el agente, cierra el juego y sal de Lunar
desde la bandeja de Windows. Si aparece **Reintentar** en el botón de
MooClient, púlsalo para volver a preparar el perfil sin cerrar el HUD.
El agente actualizado se carga al iniciar la siguiente partida.

Los controles del juego, los indicadores de mundo y Auto Clicker empiezan apagados
cada vez que abres MooClient o reinicias el juego. El HUD guarda los ajustes y mantiene los interruptores
en memoria. Abre el EXE actualizado y selecciona MooClient antes de iniciar
el perfil 1.8.9. El EXE se encarga del JAR.

Con el juego en primer plano y el menú cerrado, el HUD renueva cada 250 ms
`session.status` con el PID del juego y los módulos habilitados. Cerrar o
deseleccionar MooClient revoca los permisos. Si el proceso deja de responder,
la señal caduca a los 750 ms de la última renovación.

### HUD y ajustes

Abre el menú con **Shift derecho**. En **HUD**, activa la marca, la lista de
módulos y el teclado. En ventanas amplias, el paisaje de ejemplo muestra los
cambios de color y visibilidad. Pulsa **Edit HUD** para mover los elementos
sobre el juego. **Reset positions** recupera sus ubicaciones originales.

En las demás pestañas, haz **clic derecho** sobre una fila para ver los ajustes
o consultar su disponibilidad. En los módulos disponibles, el icono de
deslizadores también abre los ajustes. El interruptor activa y desactiva el módulo.
En **Visuals**, la fila **GUI · Keystrokes** abre el HUD con clic izquierdo
y los ajustes del teclado con clic derecho.

El [catálogo de módulos](MODULES.md) detalla los ajustes de cada pestaña,
las restricciones por tipo de partida y las entradas que faltan por implementar.

### Controles de combate y movimiento

- En **Combat → Aim Assist**, el modo **Silent** gira la cámara de forma
  visible hasta el objetivo en una sola actualización. Usa el camino angular
  corto y respeta sus propios límites de campo de visión y alcance. Se activa
  al atacar y se suspende al minar, usar un objeto o abrir una pantalla.
  Normal y Human reparten los giros según el tiempo entre actualizaciones.
  Al centrar la mira, los pequeños cambios de posición del jugador dejan de
  generar correcciones. Cuando Minecraft confirma que la mira ya está sobre
  un jugador, el módulo deja de mover la cámara.
- En **Move → Sprint**, avanza para correr. Agacharse, una colisión frontal,
  usar un objeto o tener poca comida impiden iniciar la carrera automática.
  Sprint solo puede arrancar en el suelo, sin daño reciente y con la tecla
  de salto suelta. Si Minecraft corta la carrera mientras avanzas, suelta
  la tecla de avance y vuelve a pulsarla. Tu tecla de sprint tiene prioridad.
- En **Move → No Jump Delay**, mantén pulsada tu tecla de salto. La opción
  quita la espera al estar de pie en el suelo. El juego sigue controlando el
  salto, sin generar pulsaciones adicionales. Mientras mantienes la tecla
  pulsada, Jump Reset no solicita otro salto al recibir un golpe.
- En **Combat → Auto Clicker**, el siguiente intervalo empieza cuando Windows
  termina de procesar el envío. Se cancelan los clics pendientes al perder
  el foco, desactivar el módulo o abrir el menú. Con el puente detectado se
  espera a que cargue el mundo antes de enviar clics. En Hold, suelta el botón
  que usaste en otra ventana antes de reanudar. Solo puede haber un HUD
  de esta versión abierto a la vez.

### Ajustes de Jump Reset

En **Move**, haz clic derecho en **Jump Reset**. Los tres porcentajes van
de 0 a 100 y empiezan al 100 % para conservar el comportamiento anterior.

- **Chance** decide una sola vez por golpe en el suelo si se intenta saltar.
- **Accuracy min** y **Accuracy max** delimitan la probabilidad de usar el
  retraso configurado. Se elige un porcentaje dentro del intervalo para cada
  intento. Si falla, se añaden 50 ms. Iguala ambos valores para fijar el porcentaje.
- **Delay after hit** fija la espera inicial. Si el jugador deja el suelo
  o se supera **Delay timeout**, el intento se cancela.

### Estado del puente

El launcher solo indica que MooClient está activo después de recibir un
`bridge.status` reciente con el PID del juego y ticks de mundo. Los contadores `aim_applied` y
`jump_applied` permiten comprobar acciones reales sin guardar datos de
jugadores. Con el protocolo 2 siguen disponibles Normal, Human y Jump Reset.
El protocolo 3 incorpora el giro inmediato y comprueba por separado Sprint y
No Jump Delay. **Entra a un mundo** indica que el agente está conectado
y espera la partida. **Sin conexión** indica que faltan datos recientes
del proceso activo. **Error del puente** indica que el agente informó de un
fallo. Si el error persiste o ves **Reinicia Lunar**, cierra el juego y el
launcher desde la bandeja y pulsa **Reintentar**.

El protocolo 4 identifica las funciones adicionales de cada partida. Un módulo
sin soporte no ofrece interruptor. El [catálogo completo](MODULES.md) indica
qué funciones son locales, cuáles necesitan una partida y qué sigue pendiente.
El HUD recibe una sola imagen de datos a la vez en memoria compartida. Descarta
las indicaciones tras 300 ms sin actualización. Los marcadores se ocultan al
abrir el menú, cambiar de ventana o perder la conexión.

Con **Activo · básico v5** siguen disponibles Player ESP y los marcadores
que anuncie la partida. El protocolo 6 amplía los [ajustes de Visuals](VISUALS.md) por clic derecho.
El protocolo 7 conserva ese formato de imagen y aplica también los nuevos ajustes de módulos.
Si aparece **Activo · anterior v6**, las preferencias nuevas se guardan para el próximo inicio con el puente 7.
Los marcadores usan este protocolo para distinguir los tipos de objeto,
contenedor y proyectil y para mostrar información opcional en las etiquetas.
Si el HUD indica **update**, el agente carece de soporte para esa función.
Los módulos de escritorio mantienen sus controles sin necesitar una conexión al juego.

## Estado de validación

Pasaron las pruebas Rust, las llamadas JNI con Java 8 y con la JRE 17 de Lunar,
la resolución de miembros del JAR vanilla 1.8.9 y una partida sintética que
verificó giro de cámara y Jump Reset. El puente se conectó a Lunar
1.8.9 sin Forge y el usuario confirmó que Aim Assist apuntaba. Tras observar
temblor en el seguimiento, el modo Human filtra la dirección del objetivo,
amortigua las correcciones pequeñas y mantiene el objetivo cuando dos jugadores
están casi alineados. El puente aplica los giros mediante el método de cámara
del juego, que mantiene sincronizadas las rotaciones actual y anterior usadas
por el renderizado. Hay pruebas de estabilidad y del puente con un juego
simulado. El usuario confirmó una mejora visual. Jump Reset saltó en Lunar,
pero llegaba tarde. Ahora solo responde al daño detectado mientras el jugador
está en el suelo. También reconoce otro golpe que renueva `hurtTime` antes de
llegar a cero. Las pruebas sintéticas cubren el arranque con ajustes antiguos,
el cierre normal y el forzado. La simulación también verifica el giro
inmediato, la carrera, la espera de salto y la pausa con un menú abierto.
Falta comprobar la versión nueva en una partida real de Lunar. El salto no modifica el
retroceso horizontal ya aplicado.

## Compilación

En Windows con Rust MSVC, Visual Studio C++ y un JDK con `javac` y `jar`:

```powershell
.\build.ps1
```

El script compila y prueba el runtime, empaqueta el agente con la DLL, ejecuta
las pruebas del launcher y genera `dist/MooClient.exe`. Los detalles del
agente y sus pruebas están en `moo_agent/README.md`.
