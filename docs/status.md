# Timbryx · validación parcial

## ADR 001
El nombre deriva de timbre. Búsqueda web preliminar sin coincidencias exactas. Verificar registros de marcas y paquetes directamente antes de adoptar la identidad. Símbolo T de cinco barras, cian sobre índigo, tipografía sans del sistema.

[FxSound](https://github.com/fxsound2/fxsound-app) separa aplicación y DSP, usa JUCE y declara AGPLv3. Referencia funcional de controles y perfiles. Implementación independiente. [EasyEffects](https://github.com/wwmm/easyeffects) sirve de referencia para el procesamiento por cadenas en PipeWire. [CamillaDSP](https://github.com/HEnquist/camilladsp) orienta el diseño por bloques. [AutoEq](https://github.com/jaakkopasanen/AutoEq) queda como formato de importación futuro. Para Windows evaluar APO por endpoint siguiendo el concepto de [Equalizer APO](https://sourceforge.net/projects/equalizerapo/). Faltan prototipo, registro, firma y pruebas en Windows. Investigación de mantenimiento, incidencias y licencias aún parcial. MIT propuesta pendiente de confirmación.

## ADR 002 · Audio nativo
Dos pw_stream de libpipewire se ejecutan en el mismo bucle sin callbacks RT independientes. src/pw.c adapta la API C a Rust y conecta un sink virtual con una reproducción dirigida al nodo elegido. FIFO de 8192 tramas, relleno con ceros ante falta de datos y descarte de los más antiguos si se llena. Control cada 10 ms como máximo de espera solicitada al bucle. pw-dump enumera dispositivos. El motor necesita XDG_RUNTIME_DIR. El archivo timbryx.lock evita motores simultáneos.

El DSP procesa estéreo float32 a 48 kHz. Fundido de 480 muestras entre bancos, suavizado de ganancias, retardo cruzado, expansión Mid/Side, compresión enlazada y límite de pico por muestra. La interfaz lee una instantánea atómica del centro estéreo y calcula FFT de 2048 muestras con ventana Hann, 24 bandas y RMS. Las señales en oposición de fase pueden cancelarse en esta vista. El pico conserva ambos canales.

## ADR 003 · Preferencias y servicio
Iced con tiny-skia, paleta personalizada y configuración JSON separada del perfil de audio. El servicio relee el perfil y conserva el último perfil válido ante errores de formato. La interfaz local usa un canal acotado de una configuración y reenvía el último ajuste pendiente. Falta IPC bidireccional.

## Evidencia en Fedora
- cargo fmt --all --check, cargo clippy --workspace --all-targets --locked -- -D warnings y cargo test --workspace --locked. Diez pruebas, incluidas automatización, FFT, RMS y persistencia en directorio temporal.
- cargo build --bins --examples y timeout 14 bash docs/probe.sh. El banco de pruebas requiere D-Bus, PipeWire, WirePlumber, pipewire-pulse, pactl, parec, pacat y Python. Seno virtual de 1 kHz a 0,1 con +6 dB. Pico 0,19952743 y energía por muestra referida a la duración del tono 0,01989864. Se comprobó el rechazo de una segunda instancia y la desaparición del nodo al terminar el servicio.
- cargo run --release -p timbryx-dsp --example bench. Una ejecución de 60 s de señal constante en 304,34 ms. Excluye GUI y E/S.
- Capturas X11 con preferencias temporales. Apariencia abierta mediante --settings. Falta validación interactiva completa.

## Pendientes antes de distribuir
1. Medir pérdidas y latencia sostenida, probar desconexión y recuperación del servidor, automatizar enrutamiento y verificar hardware real. No hay garantía de tiempo real ni true peak.
2. Ampliar modos de EQ y filtros, perfiles, AutoEq, convolución, LUFS, normalización y pruebas perceptuales.
3. Completar Windows, IPC, bandeja, accesibilidad y traducciones. Validar instalación de la unidad systemd y paquetes en ambas plataformas.
4. Auditar seguridad, licencias y dependencias. Falta confirmación de identidad, licencia y visibilidad antes del remoto. Mantener 0.1.0-dev local.
