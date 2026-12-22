# Timbryx · validación parcial

## ADR 001
El nombre deriva de timbre. Búsqueda web preliminar sin coincidencias exactas. Verificar registros de marcas y paquetes directamente antes de adoptar la identidad. Símbolo T de cinco barras, cian sobre índigo, tipografía sans del sistema.

[FxSound](https://github.com/fxsound2/fxsound-app) separa aplicación y DSP, usa JUCE y declara AGPLv3. Referencia funcional de controles y perfiles. Implementación independiente. [EasyEffects](https://github.com/wwmm/easyeffects) sirve de referencia para el procesamiento por cadenas en PipeWire. [CamillaDSP](https://github.com/HEnquist/camilladsp) orienta el diseño por bloques. [AutoEq](https://github.com/jaakkopasanen/AutoEq) queda como formato de importación futuro. Para Windows evaluar APO por endpoint siguiendo el concepto de [Equalizer APO](https://sourceforge.net/projects/equalizerapo/). Faltan prototipo, registro, firma y pruebas en Windows. Investigación de mantenimiento, incidencias y licencias aún parcial. MIT propuesta pendiente de confirmación.

## ADR 002 · Audio nativo
Dos pw_stream de libpipewire comparten el reloj del grafo. La captura copia las muestras en el hilo de audio y el DSP se mantiene en el bucle de control. src/pw.c adapta la API C a Rust y conecta un sink virtual con una reproducción dirigida al nodo elegido. FIFO de 8192 tramas con índices atómicos, relleno con ceros ante falta de datos y descarte de las tramas entrantes que no caben. Control cada 10 ms como máximo de espera solicitada al bucle. pw-dump enumera dispositivos. El motor necesita XDG_RUNTIME_DIR. El archivo timbryx.lock evita motores simultáneos.

El DSP procesa estéreo float32 a 48 kHz. Fundido de 480 muestras entre bancos, suavizado de ganancias, retardo cruzado, expansión Mid/Side, compresión enlazada y límite de pico por muestra. La interfaz lee una instantánea atómica de ambos canales y calcula FFT de 2048 muestras con ventana Hann, 24 bandas y RMS. El cálculo suma las potencias de los canales para conservar señales en oposición de fase. El pico conserva ambos canales.

## ADR 003 · Preferencias y servicio
Iced con tiny-skia, paleta personalizada y configuración JSON separada del perfil de audio. El servicio relee el perfil y conserva el último perfil válido ante errores de formato. La interfaz local usa un canal acotado de una configuración y reenvía el último ajuste pendiente. Falta IPC bidireccional.

## Evidencia en Fedora
- cargo fmt --all --check, cargo clippy --workspace --all-targets --locked -- -D warnings y cargo test --workspace --locked. Catorce pruebas, incluidas automatización, FFT, RMS y persistencia en directorio temporal.
- cargo build --bins --examples y timeout 14 bash docs/probe.sh. El banco de pruebas requiere D-Bus, PipeWire, WirePlumber, pipewire-pulse, pactl, parec, pacat y Python. Seno virtual de 1 kHz a 0,1 con +6 dB. Pico 0,19952743 y energía por muestra referida a la duración del tono 0,01989864. Se comprobó el rechazo de una segunda instancia y la desaparición del nodo al terminar el servicio.
- cargo run --release -p timbryx-dsp --example bench. Una ejecución de 60 s de señal constante en 304,34 ms. Excluye GUI y E/S.
- Capturas X11 con preferencias temporales. Apariencia abierta mediante --settings. Falta validación interactiva completa.

## Pendientes antes de distribuir
1. Medir pérdidas y latencia sostenida, probar desconexiones físicas y cambios de puerto, automatizar enrutamiento y verificar hardware real. No hay garantía de tiempo real ni true peak.
2. Ampliar modos de EQ y filtros, perfiles, AutoEq, convolución, LUFS, normalización y pruebas perceptuales.
3. Completar Windows, IPC del servicio independiente, accesibilidad y traducciones. Validar instalación de la unidad systemd y paquetes en ambas plataformas.
4. Auditar seguridad, licencias y dependencias. Falta confirmación de identidad, licencia y visibilidad antes del remoto. Mantener 0.1.0-dev local.

## Actualización del ecualizador y ventanas
Se verificaron 12 pruebas de Rust, incluida la respuesta de la última banda al alternar 10, 31, 15 y 10 filtros y la lectura desde disco de los tres formatos. Los filtros gráficos usan Q de 1,41, 2,14 y 4,32 respectivamente. El modo se deduce de la longitud del arreglo gain.

En Xvfb con Openbox, clics en la barra maximizaron de 1050 × 765 a 1440 × 960, restauraron el tamaño inicial, minimizaron y cerraron el proceso con éxito. En la sesión aislada también se probó el selector 31 → 15 → 10 y se capturó la pantalla con ruido de prueba dirigido a una salida virtual.


## Ventanas Wayland y bandeja

La aplicación usa iced::daemon. Las ventanas se pueden destruir y recrear sin interrumpir el hilo de PipeWire. La bandeja usa ksni y StatusNotifierItem por D-Bus. Al ocultar el mezclador se omite la FFT y se reduce la frecuencia de comprobación del motor. La interfaz conserva el perfil y los ajustes pendientes en memoria.

Se ejecutó docs/wayland-tray-test.sh con labwc en un entorno anidado. Timbryx se inició sin DISPLAY y el registro del protocolo mostró set_maximized, unset_maximized, set_minimized y la destrucción y recreación de las superficies. Se corrigió la restauración desde la bandeja tras minimizar, recreando la superficie cuando Wayland no puede deshacer la minimización mediante una petición de enfoque.

KDE registró el icono en su bandeja real. Se activaron las acciones por D-Bus y se comprobó el cambio de estado de Bypass. Con la ventana cerrada, una señal de 1 kHz a 0,1 pasó por el filtro de +6 dB y alcanzó 0,19952743 en la salida virtual. Mostrar recreó la ventana y Salir terminó el proceso y retiró el nodo. La prueba X11 sin bandeja también verificó el cierre completo.

Quedan pendientes una prueba interactiva del menú con ratón en Plasma, pruebas de desconexión prolongada. La prueba de Wayland utiliza labwc, no KWin.

## KWin y recuperación de dispositivos

La prueba sobre el escritorio Plasma utilizó una ventana Wayland de Timbryx con scripts temporales de KWin limitados al PID y al título de esa ventana. Se solicitaron maximización, restauración, minimización y cierre desde el compositor. La prueba con clics de la barra corresponde a labwc. Se comprobó la destrucción de la superficie, el cambio de salida con la interfaz cerrada, la reapertura desde la bandeja y la desaparición del nodo al salir.

El registro nativo de PipeWire alimenta la selección de salida en el motor de la aplicación y del servicio. La entrada se mantiene al reemplazar el flujo de reproducción. Al cambiar de salida se vacía la cola para no reproducir audio acumulado. Ante la caída del servidor se conserva el motor y se reintenta con esperas de hasta tres segundos.

En el servidor aislado se midieron dos ciclos completos de conexión y desconexión, pérdida y retorno del nodo original y reinicio del servidor. El pico de salida fue 0,199527 para un seno de 1 kHz a 0,1 con +6 dB. Estas pruebas no miden la duración de las interrupciones. Quedan por validar los perfiles Bluetooth con cambios de nombre y más modelos de hardware.

## Medición local de la versión optimizada · 21 de diciembre de 2026

Equipo Fedora 45 x86-64 con Intel Core i5-10300H, KWin Wayland y PipeWire a 48 kHz. La carga de prueba utilizó 31 bandas y cinco efectos. Se midió el tiempo de CPU del proceso dividido por el tiempo transcurrido y la media de diez lecturas RSS de /proc durante unos diez segundos. El 100 % equivale a un núcleo. Se excluyen el compositor y los demás procesos de audio.

| Modo | CPU de un núcleo | RSS medio |
| --- | ---: | ---: |
| Ventana visible con espectro | 5,60 % | 28,32 MiB |
| Aplicación en bandeja | 1,50 % | 21,25 MiB |
| Servicio sin interfaz | 1,70 % | 11,99 MiB |

Antes de almacenar en caché la geometría de las bandas, la misma prueba con ventana obtuvo 80,54 % y 28,77 MiB. Son ejecuciones breves, no garantías de consumo sostenido. El servicio se midió antes de la optimización gráfica. Los scripts tools/benchmark.sh y tools/desktop-benchmark.sh usan servidores temporales y destinos virtuales. El segundo abre y cierra una ventana de prueba en la sesión real de Plasma.

**Latencia digital.** Un filtro de medición de PipeWire leyó los dos monitores en el mismo ciclo. En la prueba virtual con efectos, los 11 marcadores se desplazaron 768 muestras (16 ms). En la salida analógica real, tras reconectar el jack, los cinco marcadores con perfil plano dieron 512 muestras (10,67 ms) por correlación. No se midieron el DAC, el transductor ni la latencia acústica. Los perfiles y la planificación de cada grafo difieren, por lo que la diferencia no mide el coste de los efectos.

**Conector físico.** ALSA informó on → off → on y el puerto activo cambió de auriculares a altavoces y de vuelta a auriculares. El nodo de audio interno mantuvo su nombre. El proceso inicial expiró durante la pausa anterior a la verificación de reconexión y se inició uno nuevo para la segunda medición. No se acredita continuidad de un único proceso durante el ciclo físico completo. La primera señal no produjo datos de correlación concluyentes. La segunda se midió con las demás fuentes pausadas y los audífonos fuera de los oídos.

**Paquetes de prueba.** RPM, DEB, AppImage y tar.gz locales, sin firma y sin publicación. El empaquetado comprueba que ningún símbolo requiera una glibc posterior a 2.35. Ver packaging/README.md para los límites de las pruebas de instalación.

## Compatibilidad Linux x86-64

El enlace de compatibilidad usa las bibliotecas de Ubuntu 22.04. La versión máxima de los símbolos requeridos bajó de GLIBC_2.43 a GLIBC_2.35. El ejecutable se enlaza dinámicamente con las bibliotecas del sistema de destino. El control de empaquetado rechaza regresiones. PipeWire 0.3.48 no incluye el campo requested de pw_buffer. La ruta antigua utiliza el reloj del grafo y captura en el hilo de datos. La reproducción y el DSP siguen en el hilo de control.

La prueba de contenedores ejecuta APT o DNF, comprueba las bibliotecas, enumera la salida virtual con cada formato, envía una señal estéreo de 1 kHz por el servicio y la captura en el monitor del destino. También abre la ventana en Xvfb y elimina el paquete. El umbral de la señal permite variaciones de hasta el 10 % del recuento de muestras sobre el nivel de prueba. No garantiza ausencia de cortes. Los contenedores no tienen escritorio Plasma, dispositivos físicos ni una sesión systemd de usuario.

| Contenedor x86-64 | glibc | PipeWire | Instalación limpia dev1 | Actualización a dev2 |
| --- | --- | --- | ---: | ---: |
| Ubuntu 22.04.5 LTS | 2.35 | 0.3.48 | 93 952 | 96 000 |
| Debian 12 | 2.36 | 0.3.65 | 96 000 | 96 000 |
| Fedora 43 | 2.42 | 1.4.11 | 96 000 | 96 000 |

Las cifras cuentan muestras individuales por encima de 100 en valor absoluto en PCM de 16 bits, con 96 000 esperadas entre ambos canales. La primera captura de Ubuntu quedó un 2,13 % por debajo. No se aisló la causa. La segunda prueba partió de contenedores distintos con la revisión anterior instalada. El binario de la prueba limpia y el de dev2 coincidieron byte por byte. Pasaron la apertura de ventana, la enumeración del dispositivo con los tres formatos aplicables y la eliminación del paquete en las seis ejecuciones. La prueba independiente de +6 dB en Fedora 45 obtuvo un pico de 0,199527 con entrada de 0,1.

## Escritorios Wayland y señal de los audífonos · 21 de diciembre de 2026

Se instalaron los paquetes en contenedores de Fedora 43, Ubuntu 22.04.5 y Debian 12 con sesiones de Plasma, KWin Wayland, bandeja, D-Bus, PipeWire y WirePlumber. Cada cuenta de escritorio ejecutó Timbryx sin DISPLAY. La pantalla exterior de KWin era Xvfb a 1024 × 768 de área anidada. Los clics procedían de la pantalla exterior y se comprobaron las solicitudes y respuestas xdg_toplevel del cliente. El inicio de sesión, systemd de usuario y la aceleración con GPU física quedan fuera de esta prueba. En Ubuntu el compositor anidado falló al recrear un contexto GL. Se repitió la prueba en una sesión nueva con renderizado por software.

La ventana inicial se redujo a 1000 × 700 para que quepan la barra y el panel de Plasma. En KWin 5.24, minimizar podía bloquear la siguiente solicitud de dibujo y la restauración desde la bandeja. El parche local de [softbuffer](../vendor/softbuffer/TIMBRYX.md) evita escribir en memoria aún en uso y permite atender la bandeja. Puede necesitar más memoria si el compositor tarda en liberar los búferes.

En Debian con PipeWire 0.3.65 se observó silencio después de un periodo de inactividad pese a que los puertos seguían conectados. La captura ahora copia las muestras en el hilo de datos en todas las versiones. WirePlumber 0.4.8 de Ubuntu ignoraba target.object al cambiar de salida. Se envían tanto node.target como target.object.

**Prueba física limitada.** Con la revisión dev3 se procesaron tres señales en las sesiones privadas. Se comprobó su amplitud, se redujo a la mitad y se reprodujeron mediante el servidor del anfitrión en el conector de 3,5 mm. No se modificó el volumen del sistema. Se usaron 900 Hz en Ubuntu, 1000 Hz en Debian y 1100 Hz en Fedora. El monitor del anfitrión tenía niveles incompatibles con la amplitud enviada. No se pudo aislar la contribución de cada señal en la mezcla. Esta prueba no mide la ganancia física, la latencia acústica ni el acceso directo de cada distribución a ALSA. Las revisiones posteriores se probaron en salidas aisladas.

### Resultados de dev6

| Sistema | Plasma y KWin | PipeWire | WirePlumber | Inicial | Tras 8 s | Audífonos virtuales | Retorno |
| --- | --- | --- | --- | ---: | ---: | ---: | ---: |
| Ubuntu 22.04.5 | 5.24.7 | 0.3.48 | 0.4.8 | 96 000 | 96 000 | 96 000 | 96 000 |
| Debian 12 | 5.27.5 | 0.3.65 | 0.4.13 | 96 000 | 95 488 | 96 000 | 96 000 |
| Fedora 43 | 6.7.6 | 1.4.11 | 0.5.14 | 96 000 | 96 000 | 96 000 | 96 000 |

En el ensayo del servicio se contaron muestras PCM por encima del umbral en el monitor del destino, con 96 000 esperadas. Debian registró 512 menos después de la pausa. La prueba pasó el margen de tolerancia, pero no acredita una reproducción sin cortes. Se amplió packaging/smoke-linux.sh para repetir los cuatro casos en servidores privados.

En las tres sesiones de Plasma se actualizó el paquete nativo a dev6 y se comprobó con clics maximizar, restaurar, minimizar y cerrar. El icono de la bandeja permitió volver a abrir la ventana. Con la ventana cerrada se verificaron el paso de señal con ganancia de +6 dB y los enlaces de ida y vuelta hacia los audífonos virtuales, conservando el mismo identificador de entrada. AppImage con extracción y tar.gz enumeraron el destino y abrieron Ajustes por Wayland. Se verificó la eliminación de ejecutable, lanzador y unidad de usuario al desinstalar. No se probó el montaje con FUSE.

Los paquetes sin firma conservan el límite de glibc 2.35. El parche de softbuffer forma parte del código de esta revisión. Consultar [las instrucciones de compilación](../packaging/README.md) para reproducir el enlace y las pruebas automáticas de paquetes.

## Dev6 en Fedora 45 con conector físico · 21 de diciembre de 2026

Se ejecutó directamente en Plasma Wayland el binario extraído del tar.gz dev6, con perfil plano temporal, entrada estéreo a 48 kHz y el motor de la interfaz gráfica. La suma SHA-256 del ejecutable en /proc coincidió con la del binario de los instaladores.

| Estado | ALSA Headphone Jack | Puerto activo | PID | Series PipeWire de entrada y salida | Retardo digital |
| --- | --- | --- | ---: | --- | --- |
| Antes | on | analog-output-headphones | 197361 | 3153 y 3155 | 512 muestras, 10,67 ms |
| Desconectado | off | analog-output-speaker | 197361 | 3153 y 3155 | Sin señal de prueba |
| Reconectado | on | analog-output-headphones | 197361 | 3153 y 3155 | 512 muestras, 10,67 ms |

El nodo analógico físico 58 conservó ambos enlaces estéreo. La sesión temporal de systemd mantuvo el mismo InvocationID y NRestarts igual a cero. Se cerró la instancia de prueba después de la segunda medición y se comprobó que la salida predeterminada permanecía en los audífonos.

La correlación normalizada de los cinco marcadores de cada pasada fue 1,0. Se compararon los monitores izquierdos de la entrada virtual y de la salida analógica en el mismo ciclo de PipeWire. Esta medición excluye el DAC, el transductor y la propagación acústica. Tampoco mide la duración del corte al cambiar de puerto. El ensayo acredita la continuidad en este conector compartido. Desconectar una tarjeta USB o cambiar el perfil Bluetooth son casos distintos.

Para repetir la prueba, tools/headphone-probe.py admite --attach PID junto al nombre del nodo de salida. El motor debe estar activo. Se necesitan los auxiliares tools/monitor.c y tools/correlate.c compilados como target/tools/monitor y target/tools/correlate.so. El programa comprueba el conector PCH de esta computadora, el destino estéreo y la propiedad de los nodos. Retirar los audífonos y pausar el resto del audio antes de confirmar cada señal. La captura se analiza en memoria.

### dev7 · mezclador y conexión automática

En Ubuntu 22.04 aislado con Xvfb, Openbox y una salida virtual de PipeWire, un reproductor de prueba ya activo pasó a Timbryx al encender el motor. Se respetó su cambio manual a la salida original al iniciar un segundo reproductor, que sí se conectó automáticamente. Una senoide de 1 kHz con amplitud 0,05 alcanzó 0,09976 tras aplicar +6 dB. El espectro mostró señal. Se revisó el mezclador sin scroll a 1000 × 700 y 940 × 580.

Muestra de cinco segundos con ventana visible, mismo tono y perfil, compilaciones optimizadas. dev6 registró 28 ticks y 21 588 KiB RSS. dev7 registró 23 ticks y 24 720 KiB RSS. A 100 ticks/s equivalen al 5,6 % y 4,6 % de un núcleo respectivamente. Es una comparación breve con salida virtual, sin medir latencia física ni fluidez en KWin. Las pruebas del DSP cubren los extremos de 31 Hz y 16 kHz, Claridad, Graves y la respuesta a impulso de Ambiente.

### dev8 · respuesta del mezclador en KWin

Fedora 45, KWin Wayland en una pantalla virtual privada de 1200 × 800, ventana de 1000 × 700, compilación optimizada. PipeWire recibió una señal de frecuencia variable a 48 kHz con salida virtual. Se comprobó el encendido desde la barra superior, la selección de Electronic y la secuencia de bandas 15 → 10 → 31 → 15 → 10 → 31. El rótulo Personalizado sustituyó al perfil sin superponerse. Las capturas de este directorio proceden de la prueba.

Con WAYLAND_DEBUG se midió el intervalo entre soltar el botón de cada modo y el siguiente wl_surface.commit de la ventana. Los seis valores fueron 7,4, 7,5, 13,6, 8,1, 8,1 y 27,9 ms. Esta referencia puede incluir cuadros del espectro. No mide la presentación física ni la latencia del audio. En tres segundos de reproducción se registraron 16 ticks de CPU para Timbryx (5,3 % de un núcleo a 100 Hz).

Se abrió Configuración, se seleccionó Aurora y se retiró el puntero con el audio activo. En tres segundos se contaron cero envíos de cuadros de la ventana y cuatro ticks de CPU (1,3 % de un núcleo). Dos capturas comparadas con la métrica AE dieron cero píxeles distintos. Al volver al mezclador y apagar el motor el reproductor regresó a la salida original.

### Procesamiento en tiempo real y respuesta del mezclador · 21 de diciembre de 2026

- En la sesión Fedora inicial (previo binario de depuración) el contador de errores de `timbryx.output` pasó de 267 a 276. Con dev8 optimizado, pasó de 93 a 97 en otra ventana de medición.
- El callback de reproducción de PipeWire moderno ahora procesa en su hilo de datos, con estado DSP independiente del bucle de control; PipeWire antiguo mantiene la ruta de reproducción diferida. Los controles publican la configuración más reciente por instantánea atómica y no dependen del repintado. Se mantiene el fundido de filtros, el límite de pico y el quantum solicitado.
- Prueba comparativa privada a 48 kHz con un tono continuo y cambios de perfil en 10, 15 y 31 bandas: dev8 terminó con 20 errores de salida y el candidato terminó con 0; ambos registraron 528 000 tramas y ningún bloque completamente silencioso en las 1687 ventanas interiores medidas. El contador no acredita latencia acústica ni ausencia absoluta de microcortes.
- El candidato en el escritorio real de Fedora 45 informó 0 errores de salida durante la primera muestra tras encenderlo. La ventana muestra el espectro hasta 30 Hz con señal y conserva el estado durante silencios de menos de 750 ms; un fallo real de enrutamiento sigue mostrándose por separado. 20 pruebas Rust y Clippy sin advertencias.
- No se han probado todavía otros equipos, versiones antiguas de PipeWire ni Windows con este cambio. No se publicaron paquetes.

### SoundVell · galería y nueva identidad

José aprobó la galería con seis temas destacados y un editor separado. Se incorporaron 34 paletas con controles de contraste, vista previa y una ranura personal persistente. Las preferencias personalizadas anteriores se migran sin descartarlas. El nuevo nombre visible es SoundVell; el logotipo es una onda en forma de V. Los identificadores de configuración, servicio, ejecutable y nodos PipeWire se conservan por compatibilidad. 22 pruebas Rust y Clippy sin advertencias. Los paquetes publicados no se han modificado.

### Identidad SoundAven

José eligió SoundAven como marca visible y azul lavanda (#A7B8F7) sobre grafito (#1C202A) para el icono fijo. Se mantienen las 34 paletas, perfiles y los identificadores técnicos de Timbryx. No se modifica el DSP ni se publican paquetes.

### Protección de ajustes sin guardar

Al modificar un perfil, la X de la ventana y Salir de la bandeja abren un diálogo en el idioma activo. Se puede guardar la sesión, descartar (restaurando los últimos ajustes seleccionados o guardados) o seguir editando. Un cierre con perfil intacto no pregunta. Un fallo de escritura conserva la alerta y el perfil editado. Las pruebas de la configuración usan un directorio temporal y simulan un fallo de escritura antes de permitir guardar de nuevo. Pasaron 24 pruebas y Clippy; falta la prueba visual completa con José. No se publican paquetes.

### Inicio automático

El arranque normal abre la ventana y explora los dispositivos de forma asíncrona; inicia el motor una sola vez al detectar una salida válida, con los ajustes guardados. Apagarlo manualmente cancela el inicio de esa sesión. El lanzador --settings conserva el comportamiento solo de apariencia, sin activar otro motor. En una sesión KWin y PipeWire privada, la aplicación creó el sink timbryx automáticamente sin que se pulsara el botón y conservó measurement como salida predeterminada. El lanzador de configuración no creó otro sink. Se añade tools/autostart-test.sh. 26 pruebas y Clippy aprobados; sin publicación.

### Perfiles compartibles, limitador y selección activa de salidas

Se integraron JSON versionado para importar/exportar perfiles, asociaciones opcionales de perfiles guardados por salida y selección de salidas con el motor encendido. El indicador del espectro responde a la intervención real del limitador. El importador valida tamaño/esquema/ganancias y renombra duplicados sin alterar el audio actual. Los perfiles por salida no reemplazan ajustes sin guardar. La prueba privada de PipeWire con dos salidas virtuales y un reproductor conectado confirmó los enlaces al seleccionar la segunda y volver a Auto, con el mismo nodo virtual e igual salida predeterminada del sistema. No es una prueba de ausencia acústica de cortes ni de hardware Bluetooth/USB físico. Pasaron 31 pruebas y Clippy. No se publicaron instaladores.
