import { t } from "./preferences";
import { preview, setPalette } from "./mixer";
import palettes from "./palettes.generated";

const dialog = document.querySelector<HTMLDialogElement>("#gallery")!;
const slide = document.querySelector<HTMLElement>("#slide")!;
const mixer = preview.parentElement!;
const range = document.querySelector<HTMLInputElement>("#palette")!;
const prev = document.querySelector<HTMLButtonElement>("#prev")!;
const next = document.querySelector<HTMLButtonElement>("#next")!;
const label = document.querySelector<HTMLElement>("#palette-label")!;
const fan = document.querySelectorAll<HTMLElement>(".theme-fan i");
function updateThemePreview(selected: number) {
  // Keep dark mode dark when previewing a light desktop palette.
  const palette = palettes[selected];
  const [r, g, b] = [1, 3, 5].map((i) =>
    parseInt(palette.bg.slice(i, i + 2), 16),
  );
  const dark = 0.299 * r + 0.587 * g + 0.114 * b < 128 ? palette : palettes[0];
  const style = document.documentElement.style;
  style.setProperty("--app-bg", dark.bg);
  style.setProperty("--app-text", dark.text);
  style.setProperty("--app-accent", dark.accent);
  fan.forEach((card, i) => {
    const palette = palettes[(selected + fan.length - 1 - i) % palettes.length];
    card.style.setProperty("--tone", palette.accent);
    card.style.setProperty("--base", palette.bg);
  });
}
updateThemePreview(0);
let chosen = 0;
let index = 0;
range.max = String(palettes.length - 1);
const strip = document.querySelector<HTMLElement>("#swatches")!;
const rail = strip.parentElement!;
const cycle = document.querySelector<HTMLButtonElement>("#cycle")!;
const reduced = matchMedia("(prefers-reduced-motion: reduce)");
const count = palettes.length;
// Duplicate the ends so the strip can slide across the last/first boundary.
const bars = [...palettes, ...palettes, ...palettes].map(
  ({ accent, bg, name }, i) => {
    const bar = document.createElement("i");
    bar.style.setProperty("--tone", accent);
    bar.style.setProperty("--base", bg);
    bar.title = name;
    bar.onclick = () => select(i - count, Math.sign(i - count - index));
    strip.append(bar);
    return bar;
  },
);
let timer: number | undefined;
let playing = false;
function autoplay(enabled: boolean) {
  playing = enabled;
  clearInterval(timer);
  label.setAttribute("aria-live", playing ? "off" : "polite");
  cycle.dataset.playing = String(playing);
  cycle.title = playing
    ? t("Pausar carrusel", "Pause carousel")
    : t("Reproducir carrusel", "Play carousel");
  cycle.setAttribute("aria-label", cycle.title);
  if (playing && dialog.open && !document.hidden)
    timer = window.setInterval(() => select(index + 1, 1), 4000);
}
cycle.onclick = () => autoplay(!playing);
document.addEventListener("visibilitychange", () => autoplay(playing));
reduced.addEventListener("change", () => autoplay(false));
dialog.onpointerdown = (e) => {
  if (!cycle.contains(e.target as Node)) autoplay(false);
};
function translate() {
  dialog
    .querySelector("form button")!
    .setAttribute("aria-label", t("Cerrar", "Close"));
  prev.setAttribute("aria-label", t("Tema anterior", "Previous theme"));
  next.setAttribute("aria-label", t("Tema siguiente", "Next theme"));
  document
    .querySelector("#playhead")!
    .setAttribute(
      "aria-label",
      t("Posición de la pista simulada", "Demo track position"),
    );
}
translate();
document.addEventListener("soundaven-language", translate);

function select(value: number, direction = 0) {
  const delta = value - index;
  bars[count + index].classList.remove("selected");
  index = (value + palettes.length) % palettes.length;
  const palette = palettes[index];
  range.value = String(index);
  range.setAttribute("aria-valuetext", palette.name);
  label.querySelector("strong")!.textContent = palette.name;
  label.querySelector("small")!.textContent =
    String(index + 1).padStart(2, "0") + " / " + palettes.length;
  bars[count + index].classList.add("selected");
  strip.style.setProperty("--offset", String(-count - index));
  strip.getAnimations().forEach((a) => a.cancel());
  if (direction && !reduced.matches) {
    strip.animate(
      [
        { translate: "calc(var(--step) * " + delta + ") 0" },
        { translate: "0 0" },
      ],
      { duration: 420, easing: "cubic-bezier(.22,1,.36,1)" },
    );
  }
  dialog.style.setProperty("--base", palette.bg);
  dialog.style.setProperty("--tone", palette.accent);
  setPalette(index);
  if (direction && !reduced.matches) {
    mixer.getAnimations().forEach((animation) => animation.cancel());
    mixer.animate(
      [
        { transform: `translateX(${direction * 3}%)`, opacity: 0.78 },
        { transform: "translateX(0)", opacity: 1 },
      ],
      { duration: 210, easing: "ease-out" },
    );
  }
}
document.querySelector<HTMLButtonElement>("#explore")!.onclick = () => {
  slide.append(mixer);
  dialog.showModal();
  select(chosen);
  autoplay(!reduced.matches);
};
dialog.onclose = () => {
  autoplay(false);
  document.querySelector("#stage")!.append(mixer);
  select(chosen);
};
document.querySelector<HTMLButtonElement>("#apply")!.onclick = () => {
  chosen = index;
  updateThemePreview(chosen);
  dialog.close();
};
prev.onclick = () => select(index - 1, -1);
next.onclick = () => select(index + 1, 1);
range.oninput = () => {
  autoplay(false);
  select(range.valueAsNumber, Math.sign(range.valueAsNumber - index));
};
let dragX: number | undefined;
rail.onpointerdown = (e) => {
  dragX = e.clientX;
};
rail.onpointermove = (e) => {
  if (dragX === undefined || !e.buttons) return;
  const step = bars[0].offsetWidth;
  const jumps = Math.trunc((dragX - e.clientX) / step);
  if (!jumps) return;
  rail.setPointerCapture(e.pointerId);
  dragX -= jumps * step;
  select(index + jumps);
};
rail.onpointerup = rail.onpointercancel = () => {
  dragX = undefined;
};
let scrollDelta = 0;
rail.onwheel = (e) => {
  if (e.ctrlKey) return;
  e.preventDefault();
  autoplay(false);
  scrollDelta +=
    (Math.abs(e.deltaX) > Math.abs(e.deltaY) ? e.deltaX : e.deltaY) *
    (e.deltaMode ? 16 : 1);
  if (Math.abs(scrollDelta) >= 55) {
    const dir = Math.sign(scrollDelta);
    scrollDelta = 0;
    select(index + dir, dir);
  }
};
dialog.onkeydown = (event) => {
  if (event.target !== cycle || ![" ", "Enter"].includes(event.key))
    autoplay(false);
  if (
    event.target instanceof HTMLInputElement ||
    !["ArrowLeft", "ArrowRight"].includes(event.key)
  )
    return;
  event.preventDefault();
  (event.key === "ArrowLeft" ? prev : next).click();
};
let startX: number | undefined;
slide.onpointerdown = (event) => {
  if (event.target !== preview) return;
  startX = event.clientX;
  slide.setPointerCapture(event.pointerId);
};
slide.onpointercancel = () => {
  startX = undefined;
};
slide.onpointerup = (event) => {
  if (startX === undefined) return;
  const dx = event.clientX - startX;
  startX = undefined;
  if (Math.abs(dx) > 40) (dx < 0 ? next : prev).click();
};
