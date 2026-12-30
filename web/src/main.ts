import { t } from "./preferences";
import "./wave";
import "./gallery";
import "./guide";
import "./contributors";
import "./navigation";
import { setupDownloads, setupStars } from "./downloads";

const ua = navigator.userAgent;
const system = /Android/.test(ua)
  ? "Android"
  : /iPhone|iPad|iPod/.test(ua) ||
      (/Macintosh/.test(ua) && navigator.maxTouchPoints > 1)
    ? "iOS"
    : /Windows/.test(ua)
      ? "Windows"
      : /Macintosh/.test(ua)
        ? "macOS"
        : /CrOS/.test(ua)
          ? "ChromeOS"
          : /Linux/.test(ua)
            ? "Linux"
            : "";
const linux = system === "Linux";
const windows = system === "Windows";
const compatible = linux && /x86_64|amd64/i.test(ua);
function platform() {
  const message = windows
    ? t("Windows detectado · instalador en preparación", "Windows detected · installer in preparation")
    : compatible
    ? t("Linux x86‑64 detectado", "Linux x86‑64 detected")
    : linux
      ? t(
          "Comprueba que tu equipo sea x86‑64",
          "Check that your system is x86‑64",
        )
      : system
        ? t("Sin versión para ", "Unavailable for ") + system
        : t("Solo para Linux x86‑64", "Linux x86‑64 only");
  document.querySelector("#system")!.textContent = message;
  document.querySelector(".cta span")!.textContent = windows
    ? t("Ver disponibilidad", "Check availability")
    : compatible
    ? t("Descargar para Linux", "Download for Linux")
    : t("Ver descargas", "View downloads");
  return message;
}
setupDownloads(platform);
void setupStars();

// Preserve native link behavior for modified clicks and old bookmarks.
function visitSection(hash: string, fromBookmark = false) {
  const target = document.getElementById(hash.slice(1));
  if (!target?.matches("section, body")) return;
  const url = location.pathname + location.search;
  if (fromBookmark) history.replaceState(history.state, "", url);
  else history.pushState(null, "", url);
  target.tabIndex = -1;
  target.focus({ preventScroll: true });
  target.scrollIntoView({ behavior: fromBookmark ? "instant" : "auto" });
}

for (const link of document.querySelectorAll<HTMLAnchorElement>(
  'a[href^="#"]',
)) {
  link.addEventListener("click", (event) => {
    if (
      event.button ||
      event.ctrlKey ||
      event.shiftKey ||
      event.altKey ||
      event.metaKey
    )
      return;
    event.preventDefault();
    visitSection(link.hash);
  });
}
if (location.hash) visitSection(location.hash, true);
window.addEventListener("hashchange", () => visitSection(location.hash, true));
