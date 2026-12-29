import { t } from "./preferences";
import { defaultWaveformColor, waveformColor, type Palette } from "./palette";
import { drawMixer, drawSpectrum, preview, resizeMixer } from "./mixer";
const canvas = document.querySelector<HTMLCanvasElement>(".visual canvas")!;
const ctx = canvas.getContext("2d")!;
const motion = document.querySelector<HTMLButtonElement>("#motion")!;
const profiles =
  document.querySelectorAll<HTMLButtonElement>("#profiles button");
let paused = matchMedia("(prefers-reduced-motion: reduce)").matches;
let profile = 0;
let time = 0;
let previous = 0;
let frame = 0;
let visible = false;
let previewVisible = false;
let wavePalette: Palette = {bg:"#171614",text:"#faf9f5",accent:"#ff6633"};
let defaultWave = true;
let waveColors: string[] = [];
function readPalette() {
  const root = document.documentElement;
  const mode = root.dataset.theme === "dark" ? "dark" : "light";
  const style = root.style;
  defaultWave = style.getPropertyValue("--app-wave-default") !== "0";
  wavePalette = {
    bg: style.getPropertyValue(`--app-${mode}-bg`) || (mode === "dark" ? "#171614" : "#faf9f5"),
    text: style.getPropertyValue(`--app-${mode}-text`) || (mode === "dark" ? "#faf9f5" : "#1b1a18"),
    accent: style.getPropertyValue(`--app-${mode}-accent`) || (mode === "dark" ? "#ff6633" : "#cc4016"),
  };
  waveColors = Array.from({length: 65}, (_, i) => waveformColor(wavePalette, i / 64));
}

// Relative amplitudes from bass to treble for the visual preview.
const envelopes = [
  [0.28, 0.96, 0.38, 0.81, 0.53, 0.95, 0.32],
  [0.86, 1, 0.75, 0.34, 0.24, 0.18, 0.12],
  [0.12, 0.28, 0.56, 1, 0.92, 0.35, 0.14],
  [0.72, 0.45, 0.96, 0.35, 0.77, 0.42, 1],
];
const levels = [...envelopes[0]];
let width = 0,
  height = 0;
const centers = new Float64Array(levels.length);
const spreads = new Float64Array(levels.length);
function draw() {
  if (!width || !height) return;
  const step = width < 650 ? 4 : 5;
  ctx.lineCap = "round";
  ctx.lineWidth = step * 0.65;

  // Compute the seven envelope shapes once per frame, not once per bar.
  for (let j = 0; j < levels.length; j++) {
    centers[j] = (j + 0.45) / 6.9 + 0.022 * Math.sin(time + j * 4);
    spreads[j] = 1 / (0.036 + 0.013 * Math.cos(j * 3 + time * 0.6));
  }

  // One gradient and one stroke for the entire waveform.
  const gradient = ctx.createLinearGradient(0, 0, width, 0);
  ctx.beginPath();
  for (let i = 0; i < width; i += step) {
    const x = i / width;
    let amplitude = 0.012;
    for (let j = 0; j < levels.length; j++) {
      const d = (x - centers[j]) * spreads[j];
      if (Math.abs(d) < 3) amplitude += levels[j] * Math.exp(-d * d);
    }
    const ripple =
      0.75 +
      0.14 * Math.sin(65 * x + time * 2) +
      0.08 * Math.cos(148 * x - time * 3) +
      0.03 * Math.sin(i * 11 + time * 5);
    const radius = (Math.min(0.97, amplitude * ripple) * height) / 2;
    if (i % (step * 6) === 0) {
      gradient.addColorStop(x, defaultWave
        ? defaultWaveformColor(amplitude, 9 * x + time * 0.4)
        : waveColors[Math.round(Math.max(0, Math.min(1, amplitude)) * 64)]);
    }
    ctx.moveTo(i, height / 2 - radius);
    ctx.lineTo(i, height / 2 + radius);
  }
  ctx.strokeStyle = gradient;
  ctx.clearRect(0, 0, width, height);
  ctx.stroke();
}
function animate(now: number) {
  const delta = Math.min((now - previous) / 1000, 0.05);
  previous = now;
  time += delta;
  levels.forEach(
    (level, j) => (levels[j] += (envelopes[profile][j] - level) * delta * 6),
  );
  if (visible) draw();
  if (previewVisible) drawSpectrum(time);
  frame = requestAnimationFrame(animate);
}
function sync() {
  cancelAnimationFrame(frame);
  motion.classList.toggle("paused", paused);
  motion.setAttribute(
    "aria-label",
    paused
      ? t("Reanudar animación", "Resume animation")
      : t("Pausar animación", "Pause animation"),
  );
  if (!paused && !document.hidden && (visible || previewVisible)) {
    previous = performance.now();
    frame = requestAnimationFrame(animate);
  }
}
document.addEventListener("soundaven-language", () => {
  if (preview.width > 10) drawMixer(time);
  sync();
});
readPalette();
new MutationObserver(() => {
  readPalette();
  draw();
  sync();
}).observe(document.documentElement, {
  attributeFilter: ["data-theme", "style"],
});
document.addEventListener("visibilitychange", sync);
motion.onclick = () => {
  paused = !paused;
  sync();
};
profiles.forEach((button, index) => {
  button.onclick = () => {
    profile = index;
    profiles.forEach((b) =>
      b.setAttribute("aria-pressed", String(b === button)),
    );
    if (paused) {
      levels.splice(0, levels.length, ...envelopes[index]);
      draw();
    }
  };
});
new ResizeObserver(([entry]) => {
  width = entry.contentRect.width;
  height = entry.contentRect.height;
  if (width <= 0 || height <= 0) return;
  const scale = Math.min(devicePixelRatio, 2);
  const pixelsWide = Math.max(1, Math.round(width * scale));
  const pixelsHigh = Math.max(1, Math.round(height * scale));
  if (canvas.width !== pixelsWide || canvas.height !== pixelsHigh) {
    canvas.width = pixelsWide;
    canvas.height = pixelsHigh;
  }
  ctx.setTransform(pixelsWide / width, 0, 0, pixelsHigh / height, 0, 0);
  draw();
}).observe(canvas);
new IntersectionObserver(([entry]) => {
  visible = entry.isIntersecting;
  if (visible) draw();
  sync();
}).observe(canvas);
const mixerSize = new ResizeObserver(([entry]) => {
  resizeMixer(entry.contentRect.width, time);
});
new IntersectionObserver(
  ([entry], observer) => {
    if (!entry.isIntersecting) return;
    mixerSize.observe(preview);
    observer.disconnect();
  },
  { rootMargin: "300px" },
).observe(preview);
new IntersectionObserver(([entry]) => {
  previewVisible = entry.isIntersecting;
  sync();
}).observe(preview);
