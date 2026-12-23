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
let chosen = 0;
let index = 0;
range.max = String(palettes.length - 1);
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
  index = (value + palettes.length) % palettes.length;
  const palette = palettes[index];
  range.value = String(index);
  range.setAttribute("aria-valuetext", palette.name);
  label.querySelector("strong")!.textContent = palette.name;
  label.querySelector("small")!.textContent =
    index + 1 + " / " + palettes.length;
  label.querySelector("i")!.style.background = palette.accent;
  setPalette(index);
  if (direction && !matchMedia("(prefers-reduced-motion: reduce)").matches) {
    mixer.getAnimations().forEach((animation) => animation.cancel());
    mixer.animate(
      [
        { transform: `translateX(${direction * 10}%)`, opacity: 0.4 },
        { transform: "translateX(0)", opacity: 1 },
      ],
      { duration: 260, easing: "ease-out" },
    );
  }
}
document.querySelector<HTMLButtonElement>("#explore")!.onclick = () => {
  slide.append(mixer);
  dialog.showModal();
  select(chosen);
  range.focus();
};
dialog.onclose = () => {
  document.querySelector("#stage")!.append(mixer);
  select(chosen);
};
document.querySelector<HTMLButtonElement>("#apply")!.onclick = () => {
  chosen = index;
  dialog.close();
};
prev.onclick = () => select(index - 1, -1);
next.onclick = () => select(index + 1, 1);
range.oninput = () =>
  select(range.valueAsNumber, Math.sign(range.valueAsNumber - index));
dialog.onkeydown = (event) => {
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
