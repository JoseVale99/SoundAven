import { t } from "./preferences";

const header = document.querySelector<HTMLElement>("#site-header")!;
const nav = header.querySelector<HTMLElement>("nav")!;

// A small distance in either direction prevents jitter from touch scrolling.
const revealDistance = 12;
const hideDistance = 22;
let previousY = Math.max(0, window.scrollY);
let distance = 0;
let pending = false;

function update() {
  pending = false;
  const y = Math.max(0, window.scrollY);
  const delta = y - previousY;
  previousY = y;

  if (y <= header.offsetHeight || header.querySelector(":focus-visible")) {
    distance = 0;
    header.classList.remove("is-hidden");
    return;
  }
  if (!delta) return;
  if (Math.sign(delta) !== Math.sign(distance)) distance = 0;
  distance += delta;
  if (distance >= hideDistance) {
    header.classList.add("is-hidden");
    distance = 0;
  } else if (distance <= -revealDistance) {
    header.classList.remove("is-hidden");
    distance = 0;
  }
}

window.addEventListener("scroll", () => {
  if (!pending) {
    pending = true;
    requestAnimationFrame(update);
  }
}, { passive: true });

// Hidden links remain keyboard-reachable and reveal on focus.
header.addEventListener("focusin", () => {
  header.classList.remove("is-hidden");
  distance = 0;
});
function translateNavigation() {
  nav.setAttribute("aria-label", t("Navegación principal", "Main navigation"));
}
translateNavigation();
document.addEventListener("soundaven-language", translateNavigation);
