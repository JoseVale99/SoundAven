import { t } from "./preferences";
import "./wave";
import { setupDownloads } from "./downloads";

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
const compatible = linux && /x86_64|amd64/i.test(ua);
function platform() {
  const message = compatible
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
  document.querySelector(".cta span")!.textContent = compatible
    ? t("Descargar para Linux", "Download for Linux")
    : t("Descargas para Linux", "Linux downloads");
  return message;
}
setupDownloads(platform);
