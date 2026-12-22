import { t } from "./preferences";
const canvas = document.querySelector("canvas")!;
const ctx = canvas.getContext("2d")!;
const motion = document.querySelector<HTMLButtonElement>("#motion")!;
const profiles =
  document.querySelectorAll<HTMLButtonElement>("#profiles button");
let paused = matchMedia("(prefers-reduced-motion: reduce)").matches;
let profile = 0;
let time = 0;
let previous = 0;
let frame = 0;
let visible = true;

// Relative amplitudes from bass to treble for the visual preview.
const envelopes = [
  [0.28, 0.96, 0.38, 0.81, 0.53, 0.95, 0.32],
  [0.86, 1, 0.75, 0.34, 0.24, 0.18, 0.12],
  [0.12, 0.28, 0.56, 1, 0.92, 0.35, 0.14],
  [0.72, 0.45, 0.96, 0.35, 0.77, 0.42, 1],
];
const levels = [...envelopes[0]];
function draw() {
  const w = canvas.clientWidth,
    h = canvas.clientHeight;
  ctx.clearRect(0, 0, w, h);
  const step = w < 650 ? 4 : 5;
  ctx.lineCap = "round";
  ctx.lineWidth = step * 0.65;
  for (let i = 0; i < w; i += step) {
    const x = i / w;
    let height = 0.012;
    levels.forEach((level, j) => {
      const center = (j + 0.45) / 6.9 + 0.022 * Math.sin(time + j * 4);
      const spread = 0.036 + 0.013 * Math.cos(j * 3 + time * 0.6);
      height += level * Math.exp(-(((x - center) / spread) ** 2));
    });
    const ripple =
      0.75 +
      0.14 * Math.sin(65 * x + time * 2) +
      0.08 * Math.cos(148 * x - time * 3) +
      0.03 * Math.sin(i * 11 + time * 5);
    const radius = (Math.min(0.97, height * ripple) * h) / 2;
    ctx.strokeStyle =
      "hsl(" +
      (12 + 12 * Math.sin(9 * x + time * 0.4) ** 2) +
      " 96% " +
      (54 + 21 * (1 - height)) +
      "%)";
    ctx.beginPath();
    ctx.moveTo(i, h / 2 - radius);
    ctx.lineTo(i, h / 2 + radius);
    ctx.stroke();
  }
}
function animate(now: number) {
  const delta = Math.min((now - previous) / 1000, 0.05);
  previous = now;
  time += delta;
  levels.forEach(
    (level, j) => (levels[j] += (envelopes[profile][j] - level) * delta * 6),
  );
  draw();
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
  if (!paused && visible) frame = requestAnimationFrame(animate);
}
document.addEventListener("soundaven-language", sync);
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
new ResizeObserver(() => {
  const scale = Math.min(devicePixelRatio, 2);
  canvas.width = canvas.clientWidth * scale;
  canvas.height = canvas.clientHeight * scale;
  ctx.scale(scale, scale);
  draw();
}).observe(canvas);
new IntersectionObserver(([entry]) => {
  visible = entry.isIntersecting;
  sync();
}).observe(canvas);
export {};
