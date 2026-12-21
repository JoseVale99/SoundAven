# Timbryx
Entorno experimental para Linux con Rust, PipeWire, WirePlumber y pw-dump. Compila con pkg-config, compilador C y pipewire-devel en Fedora o libpipewire-0.3-dev en Debian y Ubuntu.

Ejecuta `cargo run --locked`. Baja el volumen, elige una salida física y pulsa Iniciar. Selecciona Timbryx como salida del sistema. Las aplicaciones con salida fija pueden requerir selección manual. Evita redirigir la reproducción de Timbryx a sí misma. Vuelve a la salida física antes de detenerlo.

## Personalización

Configuración abre cinco temas y permite editar fondo, texto y acento en #RRGGBB. Guarda los cambios o cancela la vista previa. El idioma y la paleta se conservan en appearance-v1.json. También puedes abrir esta sección con `cargo run --locked -- --settings`.

Pulsa el valor de una banda o efecto para llevarlo a cero. La casilla de efecto recupera su última intensidad durante la sesión. Guardar sobrescribe el perfil local en $XDG_CONFIG_HOME/timbryx/profile-v1.json (por defecto ~/.config/timbryx). Cargar lo recupera. El inicio también lo carga.

## Segundo plano

`cargo run --locked -- --devices` muestra los nodos de salida. `cargo run --locked -- --service NODO` procesa sin ventana. Omite NODO para usar la primera salida de la lista. Usa Ctrl+C para terminarlo. La plantilla packaging/timbryx.service espera el binario en ~/.local/bin y no se instala automáticamente.

Con el servicio activo abre la interfaz y guarda el perfil para enviar cambios al motor en unos 300 ms. Evita pulsar Iniciar porque solo se admite un motor por usuario. El medidor y el espectro requieren el motor integrado de la ventana.

[Estado y pruebas](docs/status.md) · [Mezclador](docs/mixer.png) · [Apariencia](docs/appearance.png)
