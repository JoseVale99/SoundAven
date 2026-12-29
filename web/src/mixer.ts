import { t } from "./preferences";
import palettes from "./palettes.generated";
import { mixColors } from "./palette";

export const preview = document.querySelector<HTMLCanvasElement>("#preview")!;
let ctx = preview.getContext("2d")!;
// Keep the desktop coordinates while sizing the buffer to the displayed pixels.
let spectrum: CanvasGradient;
export function resizeMixer(width: number, time: number) {
  const pixels = Math.min(2000, Math.ceil(width * devicePixelRatio));
  if (!pixels || preview.width === pixels) return;
  preview.width = pixels;
  preview.height = Math.round(pixels * 0.7);
  ctx.setTransform(pixels / 1000, 0, 0, preview.height / 700, 0, 0);
  lastTime = time;
  setPalette(current);
}

export function setPalette(index: number) {
  current = index;
  ({ accent, bg, text } = palettes[index]);
  const mix = (weight: number) => mixColors(bg, text, weight / 100);
  surface = mix(5);
  control = mix(12);
  rail = mix(24);
  border = mix(13);
  preview.parentElement!.style.setProperty("--accent-color", accent);
  spectrum = spectrumGradient(index);
  drawMixer(lastTime);
}
function spectrumGradient(index: number) {
  const gradient = ctx.createLinearGradient(34, 0, 966, 0);
  gradient.addColorStop(0, index ? accent : "#ff9047");
  gradient.addColorStop(0.45, accent);
  gradient.addColorStop(0.75, index ? accent : "#ff5021");
  gradient.addColorStop(1, index ? accent : "#ff9047");
  return gradient;
}

// Render the same localized interface at native resolution for the guide,
// independently from the size of the live illustration on a small screen.
export function renderGuide(target: HTMLCanvasElement) {
  const previousContext = ctx;
  const previousSpectrum = spectrum;
  try {
    ctx = target.getContext("2d")!;
    ctx.setTransform(target.width / 1000, 0, 0, target.height / 700, 0, 0);
    spectrum = spectrumGradient(current);
    drawMixer(lastTime, false);
  } finally {
    ctx = previousContext;
    spectrum = previousSpectrum;
  }
}
let current = 0;
let { accent, text, bg } = palettes[0];
let surface: string, control: string, rail: string, border: string;
let lastTime = 0,
  start = 83;
const playhead = document.querySelector<HTMLInputElement>("#playhead")!;
playhead.addEventListener("input", () => {
  start = playhead.valueAsNumber - lastTime;
  drawSpectrum(lastTime);
});

function box(
  x: number,
  y: number,
  w: number,
  h: number,
  fill = surface,
  r = 10,
  border = "",
) {
  ctx.beginPath();
  ctx.roundRect(x, y, w, h, r);
  ctx.fillStyle = fill;
  ctx.fill();
  if (border) {
    ctx.strokeStyle = border;
    ctx.lineWidth = 1;
    ctx.stroke();
  }
}
function label(
  value: string,
  x: number,
  y: number,
  size = 15,
  color = text,
  align: CanvasTextAlign = "left",
) {
  ctx.font = size + "px system-ui,sans-serif";
  ctx.fillStyle = color;
  ctx.textAlign = align;
  ctx.textBaseline = "middle";
  ctx.fillText(value, x, y);
}
function chip(
  value: string,
  x: number,
  y: number,
  w: number,
  h = 36,
  active = false,
  size = 14,
) {
  box(x, y, w, h, active ? accent : control, 9);
  label(value, x + w / 2, y + h / 2, size, active ? bg : text, "center");
}
function dot(x: number, y: number, r: number, color: string) {
  ctx.beginPath();
  ctx.arc(x, y, r, 0, 2 * Math.PI);
  ctx.fillStyle = color;
  ctx.fill();
}
function slider(x: number, y: number, width: number, fraction: number) {
  box(x, y - 1, width, 2, rail);
  box(x, y - 1, width * fraction, 2, accent);
  dot(x + width * fraction, y, 6, accent);
  dot(x + width * fraction, y, 3, bg);
}

const gains = [6, 3, 3, 2, 1, 1, 0, 0, -1, 0];
const frequencies = [
  "31",
  "62",
  "125",
  "250",
  "500",
  "1k",
  "2k",
  "4k",
  "8k",
  "16k",
];

export function drawMixer(time: number, live = true) {
  box(0, 0, 1000, 700, bg, 0);
  label("×     −     □", 25, 32, 17);
  box(116, 20, 1, 24, rail);
  label("SoundAven", 165, 32, 19);
  dot(865, 32, 20, accent);
  label("⏻", 865, 32, 23, bg, "center");
  chip(t("Ajustes", "Settings"), 897, 14, 89);
  box(0, 64, 1000, 1, rail);
  box(16, 96, 315, 44, control);
  label("☆  " + "Natural", 32, 118);
  label("▾", 308, 118, 13, accent);
  chip(t("Importar", "Import"), 342, 100, 74);
  chip(t("Exportar", "Export"), 426, 100, 74);
  box(512, 75, 418, 40, control);
  label(
    t("Audio interno estéreo analógico", "Built-in Audio Analog Stereo"),
    522,
    95,
  );
  label("▾", 904, 95, 14, accent);
  chip("Auto", 940, 82, 44, 26, false, 12);
  label(t("Procesando audio", "Processing audio"), 512, 126, 12, accent);
  label(t("Perfil automático", "Auto profile") + " · Natural", 512, 150, 12);
  chip(t("Quitar", "Remove"), 680, 136, 68, 26, false, 12);
  chip(
    t("Usar perfil en esta salida", "Use profile for this output"),
    756,
    136,
    170,
    26,
    false,
    12,
  );
  for (const [x, y, w, h] of [
    [16, 172, 968, 126],
    [16, 308, 200, 253],
    [228, 308, 756, 253],
    [16, 572, 968, 40],
  ]) {
    box(x, y, w, h, surface, 12, border);
  }
  label(t("ESPECTRO", "SPECTRUM"), 32, 190, 12);
  // The transport stays fixed below the spectrum as the playhead advances.
  chip("|◀", 32, 266, 30, 22, false, 12);
  chip("Ⅱ", 68, 266, 30, 22, true, 12);
  chip("▶|", 104, 266, 30, 22, false, 12);
  label("♫", 142, 277, 16, accent);
  label("Horizonte  ·  SoundAven", 164, 277, 14);
  label("3:45", 968, 277, 12, text, "right");
  const effects = [
    t("Claridad", "Clarity"),
    t("Ambiente", "Room"),
    t("Amplitud", "Width"),
    t("Dinámica", "Dynamics"),
    t("Graves", "Bass"),
  ];
  effects.forEach((name, i) => {
    const y = 329 + i * 49,
      value = [18, 20, 28, 30, 25][i];
    box(30, y - 7, 13, 13, accent, 3);
    label("✓", 36, y, 11, bg, "center");
    label(name, 51, y, 14);
    label(value + "%", 198, y, 12, text, "right");
    slider(30, y + 20, 172, value / 100);
  });
  label(t("Bandas", "Bands"), 242, 334);
  ["10", "15", "31"].forEach((n, i) =>
    chip(n, 300 + i * 42, 320, 38, 28, i === 0),
  );
  label("Pre  -9 dB", 713, 334, 14);
  slider(790, 334, 104, 0.18);
  chip(t("Reiniciar", "Reset"), 901, 318, 75, 32);
  box(242, 452, 728, 1, border);
  const points = gains.map((gain, i) => ({
    x: 278 + i * 72.8,
    y: 452 - gain * 5.6,
  }));
  points.forEach(({ x }, i) => {
    box(x, 379, 1, 152, border);
    label(frequencies[i], x, 532, 12, text, "center");
  });
  ctx.beginPath();
  points.forEach(({ x, y }) => ctx.lineTo(x, y));
  for (const [width, color] of [
    [10, accent + "1a"],
    [2, accent],
  ] as const) {
    ctx.strokeStyle = color;
    ctx.lineWidth = width;
    ctx.stroke();
  }
  points.forEach(({ x, y }, i) => {
    dot(x, y, 11, accent + "20");
    dot(x, y, 6, accent);
    dot(x, y, 3, bg);
    label((gains[i] >= 0 ? "+" : "") + gains[i], x, y - 16, 12, text, "center");
  });
  label(t("Paramétrico", "Parametric") + "   963 Hz", 26, 592);
  slider(196, 592, 210, 0.08);
  label("Q 2.9", 418, 592);
  slider(470, 592, 213, 0.32);
  label("-4 dB", 700, 592);
  slider(750, 592, 218, 0.36);
  box(16, 623, 450, 40, bg, 4, rail);
  label("Natural", 28, 643);
  chip(t("Actualizar perfil", "Update preset"), 475, 626, 134, 34, false, 13);
  chip(
    t("Recordar al iniciar", "Remember on launch"),
    616,
    626,
    165,
    34,
    false,
    13,
  );
  chip(t("Deshacer", "Undo changes"), 788, 626, 115, 34, false, 13);
  label("□ Bypass", 916, 643, 14);
  label(
    "✓ " + t("Sin cambios pendientes", "No unsaved changes"),
    16,
    681,
    12,
    text + "bf",
  );
  drawSpectrum(time, live);
  if (live) document.dispatchEvent(new Event("soundaven-mixer-drawn"));
}

// Only repaint the analyzer, timeline and meters while the preview is on screen.
export function drawSpectrum(time: number, live = true) {
  const beat = Math.pow((1 + Math.cos(time * 5.2)) / 2, 5);
  if (live) preview.parentElement!.style.setProperty(
    "--pulse",
    String(0.92 + beat * 0.32),
  );
  ctx.fillStyle = surface;
  ctx.fillRect(30, 202, 940, 60);
  ctx.fillRect(490, 265, 441, 23);
  if (live) lastTime = time;
  const elapsed = (start + time) % 225;
  if (live) playhead.value = elapsed.toFixed(1);
  const seconds = String(Math.floor(elapsed % 60)).padStart(2, "0");
  label(`${Math.floor(elapsed / 60)}:${seconds}`, 545, 277, 12, text, "right");
  box(555, 275, 366, 4, rail, 2);
  box(555, 275, (366 * elapsed) / 225, 4, accent, 2);
  dot(555 + (366 * elapsed) / 225, 277, 5, accent);
  ctx.fillStyle = surface;
  ctx.fillRect(715, 179, 258, 22);
  const rms = -18 + beat * 3 + Math.sin(time * 3);
  label(
    "RMS   " +
      rms.toFixed(1) +
      "    /    " +
      t("Pico", "Peak") +
      "   " +
      (rms + 11).toFixed(1) +
      " dBFS",
    968,
    190,
    12,
    text,
    "right",
  );
  ctx.fillStyle = spectrum;
  for (let i = 0; i < 96; i++) {
    const x = i / 95;
    const energy =
      0.68 +
      0.14 * Math.sin(14 * x - time * 3) +
      0.1 * Math.cos(29 * x + time * 4) +
      0.04 * Math.sin(i * 5 + time * 7);
    const height = Math.max(2, 44 * (energy + 0.23 * beat) * (1 - x ** 4));
    ctx.fillRect(34 + i * 9.75, 232 - height / 2, 5.4, height);
  }
}
