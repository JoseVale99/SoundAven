# Timbryx · validación parcial

## ADR 001
El nombre deriva de timbre. Búsqueda web preliminar sin coincidencias exactas. Verificar registros de marcas y paquetes directamente antes de adoptar la identidad. Símbolo T de cinco barras, cian sobre índigo, tipografía sans del sistema.

[FxSound](https://github.com/fxsound2/fxsound-app) separa aplicación y DSP, usa JUCE y declara AGPLv3. Referencia funcional de controles y perfiles. Implementación independiente. [EasyEffects](https://github.com/wwmm/easyeffects) sirve de referencia para el procesamiento por cadenas en PipeWire. [CamillaDSP](https://github.com/HEnquist/camilladsp) orienta el diseño por bloques. [AutoEq](https://github.com/jaakkopasanen/AutoEq) queda como formato de importación futuro. Para Windows evaluar APO por endpoint siguiendo el concepto de [Equalizer APO](https://sourceforge.net/projects/equalizerapo/). Faltan prototipo, registro, firma y pruebas en Windows. Investigación de mantenimiento, incidencias y licencias aún parcial. MIT propuesta pendiente de confirmación.

## ADR 002
Iced 0.14 con tiny-skia, serde y JSON. src/main.rs envía ajustes a src/audio.rs mediante canal y recibe picos por atómico. El adaptador usa el monitor de un sink virtual mediante el protocolo Pulse de PipeWire. Los procesos auxiliares simplifican la prueba pero añaden latencia. dsp procesa bloques de 256 tramas float32 estéreo a 48 kHz. Biquads de campana, retardo cruzado con realimentación, expansión Mid/Side, compresión enlazada con compensación y límite de pico por muestra. Sin binaural ni garantía true peak.

## Evidencias locales en Fedora
- cargo fmt --all --check, cargo clippy --workspace --all-targets -- -D warnings y cargo test --workspace. Cuatro pruebas, incluida una de error de pactl.
- cargo build --examples y timeout 15 bash docs/probe.sh en sesión temporal D-Bus/PipeWire 1.6.12. Dos ejecuciones con seno de 1 kHz y pico 0,1. Ganancia +6 dB, resultado 0,19952743. Destino virtual, sin escucha física.
- cargo run --release -p timbryx-dsp --example bench. Una ejecución de 60 s sintéticos constantes con efectos en 290,22 ms. Excluye E/S y GUI.
- Apertura X11 en depuración, 29800 KiB RSS en reposo a los tres segundos. CPU sostenida y latencia sin medir.

## Antes de distribuir
1. Sustituir E/S bloqueante por filtro nativo con cancelación y cola acotada. Hoy detener puede bloquear si el servidor deja de entregar datos. Probar desconexión, cambios de destino, bucles, restauración y reinicios.
2. Suavizar coeficientes, medir transitorios, validar cada efecto, ampliar EQ, añadir análisis FFT/LUFS, perfiles múltiples y pruebas prolongadas.
3. Completar Windows, servicio, IPC, bandeja, traducciones, accesibilidad, automatización gráfica y matriz de hardware.
4. Revisar dependencias y licencias, auditar, empaquetar, instalar y desinstalar en cada plataforma. Confirmar propietario, nombre, licencia y visibilidad antes del remoto. Requerir autorización separada para publicar. Mantener 0.1.0-dev local.
