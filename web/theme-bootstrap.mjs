// Generate a small blocking, same-origin script from the shared palette rules.
export function buildThemeBootstrap(palettes, webPalette) {
  const variants = palettes.map((palette, index) => [
    webPalette(palette, false, index === 0),
    webPalette(palette, true, index === 0),
  ]);
  return `(() => {
  const variants = ${JSON.stringify(variants)};
  const root = document.documentElement;
  let mode = matchMedia("(prefers-color-scheme: dark)").matches ? "dark" : "light";
  let index = 0;
  try {
    const savedMode = localStorage.getItem("soundaven.theme");
    if (savedMode === "dark" || savedMode === "light") mode = savedMode;
    const saved = Number(localStorage.getItem("soundaven.palette"));
    if (Number.isInteger(saved) && saved >= 0 && saved < variants.length) index = saved;
  } catch {}
  const style = root.style;
  style.setProperty("--app-wave-default", index === 0 ? "1" : "0");
  for (const [offset, name] of ["light", "dark"].entries()) {
    const palette = variants[index][offset];
    for (const key of ["bg","text","accent"]) style.setProperty("--app-" + name + "-" + key, palette[key]);
  }
  root.dataset.theme = mode;
})();\n`;
}
