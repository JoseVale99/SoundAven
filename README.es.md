# Timbryx
Entorno experimental para Linux con Rust, PipeWire, pipewire-pulse y utilidades pactl, parec y pacat.

Ejecuta `cargo run --locked`. Baja el volumen, elige una salida física y pulsa Iniciar. Selecciona Timbryx como salida del sistema. Las aplicaciones con salida fija pueden requerir selección manual. Evita redirigir la reproducción de Timbryx a sí misma. Vuelve a la salida física antes de detenerlo. Si el proceso termina abruptamente, identifica el módulo con `pactl list short modules` y descarga exclusivamente el de sink_name=timbryx con `pactl unload-module ID`.

Pulsa el valor de una banda para restablecerla. Guardar sobrescribe el perfil local en $XDG_CONFIG_HOME/timbryx/profile-v1.json (por defecto ~/.config/timbryx). Cargar lo recupera. El inicio también lo carga.

[Estado y pruebas](docs/status.md) · [Captura previa al ajuste de altura](docs/ui.png)
