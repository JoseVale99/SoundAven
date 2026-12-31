# SoundAven

[Licencia MIT](LICENSE) · [English](README.md)

> SoundAven se llamaba Timbryx. Los identificadores de ejecutable, servicio y nodo de audio conservan `timbryx` para mantener los perfiles y rutas.

![Logo SoundAven](assets/timbryx.svg)

Ecualizador estéreo para Linux y Windows, con PipeWire y WASAPI, motor Rust e interfaz Iced. Elige entre 10, 15 y 31 bandas y guarda tus ajustes por perfil.

![Interfaz SoundAven con 31 bandas y analizador integrado](docs/mixer.png)

*Interfaz de escritorio renderizada con una señal de prueba sintética.*

[Guía de la versión candidata para Windows x64](docs/windows-preview.md).

## Descargas para Linux

La [web de SoundAven](https://soundaven.dev.ar/) ofrece la versión candidata para Linux x86-64 en AppImage, DEB, RPM y TAR.GZ, con sumas SHA-256. Probada en Ubuntu 22.04, Debian 12 y Fedora 43. La [release multiplataforma](https://github.com/JoseVale99/SoundAven/releases/tag/v0.1.0-rc3) incluye el instalador Windows y los paquetes Linux con sus identificadores rc2 originales.

## Descargas para Windows

Descarga la versión candidata x64 en [GitHub Releases](https://github.com/JoseVale99/SoundAven/releases). El instalador permite instalar VB-CABLE de VB-Audio, crear un acceso directo y arrancar con la sesión. El controlador está firmado por Microsoft; el instalador de SoundAven todavía no cuenta con certificado propio. Probado en Windows 11 x64. Si instalas el controlador, reinicia Windows y selecciona **CABLE Input** (no CABLE In 16ch) como salida de Windows o del reproductor. En SoundAven selecciona tus auriculares o altavoces físicos. Restaura la salida física al cerrar la aplicación. Consulta la [guía de Windows](docs/windows-preview.md).

El código propio de SoundAven tiene licencia MIT; VB-CABLE es donationware y conserva su licencia y avisos originales. Puedes apoyar a VB-Audio en [vb-cable.com](https://www.vb-cable.com/).

## Primer inicio (Linux)

Necesitas Rust estable, Cargo, PipeWire, WirePlumber y pw-dump. Compila con pkg-config, compilador C y pipewire-devel en Fedora o libpipewire-0.3-dev en Debian y Ubuntu.

Ejecuta `cargo run --release --locked`. Baja el volumen. SoundAven enciende el motor automáticamente al abrirse si hay una salida física. Puedes elegir otra salida con el motor activo o desactivar los efectos con el botón de encendido sin detener la música. SoundAven conecta los reproductores compatibles de esa salida al encender y al iniciar la reproducción. Usa `pactl` (pulseaudio-utils) y pipewire-pulse. La salida predeterminada del sistema se conserva. Puedes desactivar la conexión automática en Configuración antes de encender el motor.

Comprueba que aparezca **Procesando audio** y que el espectro se mueva. Si indica **Esperando audio**, selecciona SoundAven en la salida del reproductor. Mantén la reproducción del propio SoundAven en la salida física. Desmarca Bypass para escuchar los ajustes.

## En reproducción (Linux/MPRIS)

Debajo del espectro se muestran el título y el artista que comparte un reproductor del escritorio mediante MPRIS. Si el reproductor informa de la posición y la duración, una barra muestra el avance de la pista. Haz clic o arrastra la barra para adelantar o retroceder si el reproductor lo permite. En caso contrario, la barra solo indica el progreso. Pasa el cursor sobre el título para leer el texto completo. Los botones permiten retroceder, reproducir, pausar o avanzar según las funciones del reproductor. Una pista en reproducción tiene prioridad sobre una en pausa. La información procede del escritorio y puede corresponder a otra salida de audio.

SoundAven escucha cambios en el bus de sesión. No identifica canciones a partir del audio, descarga portadas ni guarda el historial. Si ningún reproductor compatible comparte un título, se oculta el minirreproductor.

## Perfiles portátiles y por dispositivo

Importa y exporta perfiles JSON de SoundAven desde el selector de perfiles. Se validan los ajustes y se genera otro nombre si ya existe; el perfil importado no altera el audio hasta seleccionarlo. Selecciona un perfil guardado y pulsa **Usar perfil en esta salida** para recuperarlo automáticamente al conectar el dispositivo. La sesión recordada tiene prioridad al abrir la app. Pausar o reactivar el motor en la misma salida física conserva el ecualizador actual. Los perfiles automáticos solo se aplican al cambiar realmente de salida y los cambios sin guardar tienen prioridad. Elige cualquier salida disponible con el motor activo o usa Auto para volver a la selección automática. Si el limitador reduce picos, aparece un aviso; baja la preamplificación si persiste.

## Conectar y desconectar audífonos

Con el motor encendido, SoundAven escucha los eventos de PipeWire aunque cierres la ventana. Si conectas una salida que se identifica como audífonos, la usa temporalmente. **Al desconectarla el sonido puede volver a los altavoces** si eran la salida elegida al iniciar. Si esa salida tampoco está disponible, SoundAven conserva el dispositivo virtual y espera a que vuelva una salida válida.

Si quieres escuchar solo por audífonos, selecciónalos antes de iniciar el motor. Cuando se desconecten, SoundAven esperará a que reaparezca su nombre de nodo o se conecten otros audífonos reconocidos. Con el motor detenido, el selector de la ventana se actualiza cada tres segundos.

La detección usa nombre, descripción y tipo publicados por PipeWire. Algunos dispositivos Bluetooth o USB solo anuncian un modelo y pueden requerir selección manual. Si el conector analógico comparte nodo con los altavoces, WirePlumber gestiona el cambio de puerto. Tras reiniciar PipeWire puede ser necesario volver a seleccionar SoundAven como salida del sistema.

## Personalización

El tema predeterminado de SoundAven combina naranja y grafito. Configuración organiza los temas y las preferencias generales en una barra lateral izquierda. Elige entre 35 temas; al seleccionar uno o cambiar el idioma se aplica y guarda al instante. El editor separado permite guardar o cancelar una paleta propia. El icono de la barra superior sigue el acento del tema, sin cambiar el icono nativo. El idioma y la paleta se conservan en appearance-v1.json. También puedes abrir esta sección con `cargo run --release --locked -- --settings`.

Haz clic derecho en una banda o pulsa el porcentaje de un efecto para llevarlo a cero. La casilla de efecto recupera su última intensidad durante la sesión. **Recordar al iniciar** escribe los ajustes que se recuperan al abrir SoundAven en $XDG_CONFIG_HOME/timbryx/profile-v1.json (por defecto ~/.config/timbryx). **Deshacer cambios** vuelve a los últimos ajustes seleccionados o guardados.

## Cerrar la ventana y seguir escuchando

Con una bandeja compatible con StatusNotifierItem, pulsa **×** para ocultar la ventana. El motor mantiene la salida y los ajustes en memoria. No necesitas iniciar el servicio por separado. Guarda tu sesión si quieres recuperar los ajustes después de salir del proceso.

| Acción en la bandeja | Resultado |
| --- | --- |
| Clic en el icono o **Mostrar SoundAven** | Vuelve al ecualizador |
| **Activar efectos** o **Desactivar efectos** | Activa o desactiva los efectos; la reproducción continúa |
| **Bypass** | Activa o desactiva el procesamiento sin quitar el dispositivo virtual |
| **Salir** | Detiene el motor y termina SoundAven |

Si cambiaste manualmente la salida del sistema, vuelve a elegir la salida física antes de salir. Al pasar el puntero por **×** verás si la ventana se ocultará o si la aplicación se cerrará. Si el escritorio no ofrece bandeja, **×** termina SoundAven. Si el anfitrión de la bandeja desaparece con la ventana cerrada, SoundAven intenta volver a mostrarla.

## Servicio independiente sin interfaz

`cargo run --locked -- --devices` muestra los nodos de salida. `cargo run --locked -- --service NODO` procesa sin ventana. Omite NODO para usar la primera salida de la lista. Usa Ctrl+C para terminarlo. La plantilla packaging/timbryx.service espera el binario en ~/.local/bin y no se instala automáticamente.

Con el servicio activo abre la interfaz y guarda el perfil para enviar cambios al motor en unos 300 ms. Evita encender un segundo motor porque solo se admite un motor por usuario. El medidor y el espectro requieren el motor integrado de la ventana.

[Estado y pruebas](docs/status.md) · [Mezclador](docs/mixer.png) · [Apariencia](docs/appearance.png)

## Perfiles y curva de ecualización

El espectro se pausa mientras eliges un perfil o tema. El audio sigue procesándose. En **Bandas** puedes elegir con un clic [10](docs/mode10.png), [15](docs/mode15.png) o [31](docs/mixer.png). Al cambiar de modo, SoundAven interpola las ganancias en una escala logarítmica de frecuencias. Guarda una copia antes de reducir el número de bandas para conservar los ajustes finos. Cada perfil recupera su modo y todas sus ganancias. Los perfiles antiguos de diez bandas siguen funcionando.

El selector superior reúne 12 perfiles de fábrica y tus perfiles locales. Arrastra una banda para cambiar su ganancia entre −12 y +12 dB. Con el botón derecho la devuelves a cero. La curva conecta las ganancias configuradas, no representa una medición acústica.

Escribe un nombre nuevo y pulsa **Guardar como perfil** para conservar el número de bandas, ganancias, preamplificación, filtro paramétrico, efectos y bypass. Selecciona un perfil propio y pulsa **Actualizar perfil** para sobrescribirlo o escribe otro nombre para guardar una copia. Los nombres de fábrica están reservados. La biblioteca se conserva en presets-v1.json, junto al archivo de sesión. **Recordar al iniciar** actualiza únicamente el estado de inicio y el perfil que lee el servicio. La línea de estado indica si hay cambios sin guardar y las acciones no disponibles se desactivan. Busca perfiles por nombre en el selector; los perfiles personales aparecen primero con una estrella.

La barra superior incluye cerrar, minimizar y maximizar/restaurar a la izquierda. Arrastra desde el título para mover la ventana o haz doble clic para alternar la maximización.

## Instaladores locales y rendimiento

Los paquetes de desarrollo para Linux x86-64 se generan en `target/dist`. [Guía de empaquetado](packaging/README.md) · [Pruebas de Wayland, audio y rendimiento](docs/status.md). Los paquetes de compatibilidad requieren glibc 2.35 o posterior y PipeWire.

### Inicio con la sesión

Los paquetes DEB y RPM arrancan SoundAven en la bandeja al iniciar sesión. En AppImage y el archivo portátil, abre la aplicación por primera vez desde una ubicación permanente. En **Configuración → General → Iniciar SoundAven al iniciar sesión** puedes desactivarlo o volver a activarlo. Si abres otra vez la aplicación, se muestra el mezclador existente sin iniciar otro motor. No habilites a la vez el servicio systemd independiente. En Windows el instalador registra el inicio en segundo plano; se comprobó en Windows 11.
