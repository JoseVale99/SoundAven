import { t } from "./preferences";
import { preview, renderGuide, appearanceGuideRegion, type GuideRegion } from "./mixer";

const guide = document.querySelector<HTMLElement>("[data-guide]")!;
const buttons = Array.from(guide.querySelectorAll<HTMLButtonElement>(".guide-steps button"));
const copies = Array.from(guide.querySelectorAll<HTMLElement>("[data-guide-copy]"));
const screen = guide.querySelector<HTMLElement>(".guide-screen")!;
const full = guide.querySelector<HTMLCanvasElement>("#guide-mixer")!;
const detail = guide.querySelector<HTMLCanvasElement>("#guide-detail")!;
const highlight = guide.querySelector<HTMLElement>(".guide-highlight")!;
// Regions in the existing localized SoundAven desktop illustration.
const regions: { focus: GuideRegion; crop: GuideRegion }[] = [
  {focus:[505,70,485,92], crop:[484,62,516,110]},
  {focus:[225,306,758,255], crop:[215,300,785,270]},
  {focus:[907,620,80,48], crop:[780,608,220,75]},
  {focus:[12,620,894,48], crop:[455,610,456,97]},
];
let selected = 0;
let pending = 0;
function draw() {
  pending = 0;
  const settings = selected === 4;
  const {focus: [x,y,w,h], crop: [cx,cy,cw,ch]} = settings ? appearanceGuideRegion() : regions[selected];
  renderGuide(full, settings);
  highlight.style.left = x/10+"%";
  highlight.style.top = y/7+"%";
  highlight.style.width = w/10+"%";
  highlight.style.height = h/7+"%";
  // Keep the intrinsic aspect ratio. Render at the actual pixel density
  // (at least 2x), not by stretching an image from the overview.
  const maxHeight = 205;
  const cssWidth = Math.min(screen.clientWidth - 24, cw/ch*maxHeight);
  const factor = Math.max(2, cssWidth/cw * window.devicePixelRatio);
  detail.width = Math.round(cw*factor);
  detail.height = Math.round(ch*factor);
  detail.style.width = "min(100%, " + cw/ch*maxHeight + "px)";
  renderGuide(detail, settings, [cx,cy,cw,ch]);
}
function refresh() { if (!pending) pending = requestAnimationFrame(draw); }
function select(index: number) {
  selected = index;
  buttons.forEach((button, i) => button.setAttribute("aria-pressed", String(index === i)));
  copies.forEach((copy,i) => { copy.hidden = i !== index; });
  screen.dataset.step = String(index);
  refresh();
}
buttons.forEach((button, index) => button.addEventListener("click", () => select(index)));
function translate() { guide.querySelector(".guide-steps")!.setAttribute("aria-label", t("Guía rápida","Quick start")); refresh(); }
document.addEventListener("soundaven-language", translate);
document.addEventListener("soundaven-mixer-drawn", refresh);
const resize = new ResizeObserver(refresh);
resize.observe(preview);
resize.observe(screen);
new IntersectionObserver(entries=>{ if (entries[0].isIntersecting) refresh(); }).observe(screen);
translate();
select(0);
