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
export type GuideRegion = readonly [number, number, number, number];
// Render vector controls directly at the zoom target's resolution. Never
// upscale a cropped bitmap from the smaller overview canvas.
export function renderGuide(target: HTMLCanvasElement, settings = false, region: GuideRegion = [0, 0, 1000, 700]) {
  const previousContext = ctx;
  const previousSpectrum = spectrum;
  try {
    ctx = target.getContext("2d")!;
    const [x, y, w, h] = region;
    const sx = target.width / w, sy = target.height / h;
    ctx.setTransform(sx, 0, 0, sy, -x * sx, -y * sy);
    spectrum = spectrumGradient(current);
    if (settings) drawSettings();
    else drawMixer(lastTime, false);
  } finally {
    ctx = previousContext;
    spectrum = previousSpectrum;
  }
}
let current = 0;
let { accent, text, bg } = palettes[0];
let surface: string, control: string, rail: string, border: string;
let lastEqTime = -Infinity;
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

// Same static waveform mark as the native title bar, tinted by its palette.
function mark(x: number, y: number, size: number, color: string) {
  const points = [[15,46],[27,46],[37,26],[53,69],[66,36],[72,46],[81,46]];
  ctx.beginPath();
  points.forEach(([px,py], i) => {
    const pos = [x + px * size / 96, y + py * size / 96] as const;
    if (i === 0) ctx.moveTo(...pos); else ctx.lineTo(...pos);
  });
  ctx.strokeStyle = color;
  ctx.lineWidth = size / 12;
  ctx.lineJoin = "round";
  ctx.lineCap = "round";
  ctx.stroke();
}
function titleBar(settings = false) {
  box(0, 0, 1000, 700, bg, 0);
  label("×     −     □", 25, 32, 17);
  box(116, 20, 1, 24, rail);
  mark(126, 18, 28, accent);
  label("SoundAven", 165, 32, 19);
  dot(865, 32, 20, accent);
  label("⏻", 865, 32, 23, bg, "center");
  chip(settings ? t("Volver", "Back") : t("Ajustes", "Settings"), 897, 14, 89);
  box(0, 64, 1000, 1, rail);
}
function searchIcon(x: number, y: number) {
  ctx.beginPath();
  ctx.arc(x, y, 5, 0, Math.PI * 2);
  ctx.moveTo(x + 4, y + 4);
  ctx.lineTo(x + 8, y + 8);
  ctx.strokeStyle = accent;
  ctx.lineWidth = 1.5;
  ctx.stroke();
}
function transport(x: number, kind: "prev" | "pause" | "next") {
  const active = kind === "pause";
  box(x, 266, 30, 22, active ? accent : control, 6);
  ctx.fillStyle = active ? bg : text;
  if (active) {
    ctx.fillRect(x + 11, 271, 3, 12); ctx.fillRect(x + 17, 271, 3, 12);
    return;
  }
  const left = kind === "prev";
  ctx.fillRect(x + (left ? 9 : 20), 272, 2, 10);
  ctx.beginPath();
  ctx.moveTo(x + (left ? 20 : 10), 271);
  ctx.lineTo(x + (left ? 12 : 18), 277);
  ctx.lineTo(x + (left ? 20 : 10), 283);
  ctx.closePath();
  ctx.fill();
}

// Keep the active card in view, even when the preview palette isn't one of
// the first twelve. Use the same card geometry for drawing and annotation.
function visibleThemeIndices() {
  const items = Array.from({length: 12}, (_,i) => i);
  if (current >= items.length) items[items.length - 1] = current;
  return items;
}
function themeCardPosition(i: number) {
  return {x: 200 + (i % 3) * 258, y: 168 + Math.floor(i / 3) * 108};
}
export function appearanceGuideRegion(): {focus: GuideRegion; crop: GuideRegion} {
  const {x,y} = themeCardPosition(visibleThemeIndices().indexOf(current));
  return {focus:[x-2,y-2,252,100],crop:[x-5,y-6,258,108]};
}

// Share the actual gallery palettes; render only visible cards in the guide.
function drawSettings() {
  titleBar(true);
  box(0,65,176,635,mixColors(bg,text,.028),0);
  box(176,65,1,635,border,0);
  label(t("Ajustes", "Settings"), 20, 92, 13, mixColors(bg,text,.65));
  box(12,110,152,42,mixColors(bg,accent,.13),8);
  label("▦", 27, 131, 17, accent);
  label(t("Temas","Themes"), 52, 131, 15, accent);
  label("☷", 27, 181, 17);
  label("General", 52, 181, 15);
  label(t("Apariencia","Appearance"), 199, 99, 27);
  label(t("Descubre los temas","Discover themes"), 199, 142, 21);
  chip(t("Ver destacados","Show featured"), 818, 125, 147, 31, false, 13);
  visibleThemeIndices().forEach((index, i) => {
    const palette = palettes[index];
    const {x,y} = themeCardPosition(i);
    box(x,y,248,96,bg,9,index === current ? accent : mixColors(bg,text,.09));
    box(x+5,y+5,238,64,palette.bg,7);
    label("SoundAven",x+15,y+21,12,palette.text);
    label("EQ",x+229,y+21,11,palette.accent,"right");
    [palette.accent,palette.text,mixColors(palette.bg,palette.accent,.45)].forEach((color,j) =>
      box(x+15+j*75,y+49,69,6,color,3));
    label(palette.name,x+6,y+82,12,text);
    if (index === current) label("✓",x+232,y+82,12,accent,"right");
  });
  box(984,168,4,168,mixColors(bg,text,.25),2);
  label(t("Mi tema","My theme"), 207, 630, 15);
  label(t("Los temas se aplican al instante","Themes apply instantly"), 207, 651, 12, mixColors(bg,text,.75));
}

export function drawMixer(time: number, live = true) {
  titleBar();
  box(16, 96, 315, 44, control);
  searchIcon(35, 117);
  label("Natural", 54, 118);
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
  transport(32,"prev");
  transport(68,"pause");
  transport(104,"next");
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
  chip(t("Espectro","Spectrum"), 433, 320, 82, 28, true, 12);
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
  drawSpectrum(time, live, true);
  if (live) document.dispatchEvent(new Event("soundaven-mixer-drawn"));
}

// Repaint only the plot area and keep the EQ simulation at the desktop's 25 fps.
function drawEq(time: number) {
  const left = 270, right = 968, top = 375, bottom = 523;
  const width = right - left, height = bottom - top;
  ctx.fillStyle = surface;
  ctx.fillRect(241, 356, 735, 195);
  box(left,top,width,height,mixColors(surface,bg,.45),8);
  const bars = ctx.createLinearGradient(0,top,0,bottom);
  bars.addColorStop(0,accent+"54"); bars.addColorStop(1,accent+"1c");
  ctx.beginPath();
  for (let i=0;i<24;i++) {
    const h = Math.max(2,height*(.45 + .23*Math.sin(time*3+i*.67) + .12*Math.cos(i*1.3-time*2))*(1-i/34));
    const cell = width/24;
    ctx.roundRect(left+(i+.21)*cell,bottom-h,cell*.58,h,3);
  }
  ctx.fillStyle = bars; ctx.fill();
  for (const db of [-12,-6,0,6,12]) {
    const y = top + (12-db)/24*height;
    box(left,y,width,1,mixColors(surface,text,db===0?.28:.08),0);
    label(db===0?"0":(db>0?"+":"")+db.toString(), left-8,y,10,mixColors(surface,text,.65),"right");
  }
  const points = gains.map((gain,i)=>({x:left+(i+.5)*width/gains.length,y:top+(12-gain)/24*height}));
  points.forEach(({x},i)=>{
    box(x,top,1,height,mixColors(surface,text,.06),0);
    label(frequencies[i],x,bottom+12,11,mixColors(surface,text,.75),"center");
  });
  const trace=()=>{
    ctx.moveTo(left,points[0].y);
    ctx.lineTo(points[0].x,points[0].y);
    for(let i=1;i<points.length;i++) {
      const a=points[i-1],b=points[i],mid=(a.x+b.x)/2;
      ctx.bezierCurveTo(mid,a.y,mid,b.y,b.x,b.y);
    }
    ctx.lineTo(right,points[points.length-1].y);
  };
  ctx.beginPath(); trace(); ctx.lineTo(right,bottom); ctx.lineTo(left,bottom); ctx.closePath();
  const fill=ctx.createLinearGradient(0,top,0,bottom);
  fill.addColorStop(0,accent+"30"); fill.addColorStop(1,accent+"04");
  ctx.fillStyle=fill;ctx.fill();
  ctx.beginPath();trace();ctx.strokeStyle=accent;ctx.lineWidth=2.1;ctx.stroke();
  points.forEach(({x,y},i)=>{
    dot(x,y,6,bg);dot(x,y,4.5,accent);
    label((gains[i]>=0?"+":"")+gains[i],x,y-14,11,text,"center");
  });
}

// Only repaint the analyzer, timeline and meters while the preview is on screen.
export function drawSpectrum(time: number, live = true, force = false) {
  if (force || !live || time < lastEqTime || time - lastEqTime >= .04) {
    drawEq(time);
    if (live) lastEqTime = time;
  }
  const beat = Math.pow((1 + Math.cos(time * 5.2)) / 2, 5);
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
