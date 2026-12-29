const root = document.documentElement;
const theme = document.querySelector<HTMLButtonElement>("#theme")!;
const language = document.querySelector<HTMLButtonElement>("#language")!;
const systemDark = matchMedia("(prefers-color-scheme: dark)");
let english = !navigator.language.toLowerCase().startsWith("es");
let manualTheme = false;
try {
  const saved = localStorage.getItem("soundaven.lang");
  if (saved) english = saved === "en";
  const savedMode = localStorage.getItem("soundaven.theme");
  manualTheme = savedMode === "dark" || savedMode === "light";
} catch {
  /* Preferences still work when storage is blocked. */
}

function save(key: string, value: string) {
  try {
    localStorage.setItem("soundaven." + key, value);
  } catch {
    /* Session only. */
  }
}

export const t = (es: string, en: string) => (english ? en : es);
function updateTheme(dark: boolean) {
  root.dataset.theme = dark ? "dark" : "light";
  theme.title = dark
    ? t("Usar tema claro", "Use light theme")
    : t("Usar tema oscuro", "Use dark theme");
  theme.setAttribute("aria-label", theme.title);
}
systemDark.onchange = () => {
  if (!manualTheme) updateTheme(systemDark.matches);
};
theme.onclick = () => {
  manualTheme = true;
  updateTheme(root.dataset.theme !== "dark");
  save("theme", root.dataset.theme!);
};

const translations = Array.from(
  document.querySelectorAll<HTMLElement>("[data-en]"),
  (element) => ({ element, es: element.textContent!, en: element.dataset.en! }),
);

function translate() {
  root.lang = t("es", "en");
  language.textContent = language.lang = t("en", "es");
  language.title = t("Switch to English", "Cambiar a español");
  language.setAttribute("aria-label", language.title);
  document.title =
    "SoundAven | " + t("Ecualizador para Linux y Windows", "Linux and Windows equalizer");
  document.querySelector<HTMLMetaElement>("meta[name=description]")!.content =
    t(
      "Ecualizador nativo en Rust para Linux y Windows, con hasta 31 bandas y perfiles por dispositivo. La versión de Windows está en preparación.",
      "Native Rust equalizer for Linux and Windows, with up to 31 bands and per-device profiles. The Windows version is in preparation.",
    );
  document.querySelector(".platforms")!.setAttribute("aria-label", t("Plataformas", "Platforms"));
  for (const { element, es, en } of translations)
    element.textContent = t(es, en);
  document
    .querySelector("form button")!
    .setAttribute("aria-label", t("Cerrar", "Close"));
  document
    .querySelector("#profiles")!
    .setAttribute(
      "aria-label",
      t("Perfiles de la animación", "Animation profiles"),
    );
  document
    .querySelector("#preview")!
    .setAttribute(
      "aria-label",
      t(
        "Mezclador de SoundAven con minirreproductor, barra de progreso y espectro simulado, curva de 10 bandas y efectos",
        "SoundAven mixer with mini player, progress bar, simulated spectrum, 10-band curve and effects",
      ),
    );
  updateTheme(manualTheme ? root.dataset.theme === "dark" : systemDark.matches);
}
translate();
language.onclick = () => {
  english = !english;
  translate();
  save("lang", root.lang);
  document.dispatchEvent(new Event("soundaven-language"));
};
