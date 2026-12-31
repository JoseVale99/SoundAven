import buildStars from "./stars.generated";
import { t } from "./preferences";
import { releases, repository, publicReleases, linuxPackage, windowsInstaller, type Release, type PackageFile } from "./releases";
export async function setupStars() {
  const link = document.querySelector<HTMLAnchorElement>("#stars")!;
  const counter = link.querySelector("b")!;
  let stars: number | undefined = buildStars;
  function renderStars() {
    if (stars === undefined) return;
    const lang = document.documentElement.lang;
    const full = stars.toLocaleString(lang);
    counter.textContent =
      stars < 1000
        ? full
        : stars.toLocaleString(lang, {
            notation: "compact",
            maximumFractionDigits: 1,
          });
    link.title = t(`Estrellas en GitHub: ${full}`, `GitHub stars: ${full}`);
    link.setAttribute("aria-label", link.title);
  }
  document.addEventListener("soundaven-language", renderStars);
  renderStars();
  const key = "soundaven.stars";
  try {
    const cached = JSON.parse(localStorage.getItem(key) || "null");
    if (Number.isSafeInteger(cached?.count) && cached.count >= 0) {
      stars = cached.count;
      renderStars();
      if (Date.now() - cached.time < 900000) return;
    }
  } catch {
    /* Storage may be blocked. */
  }
  try {
    const response = await fetch(repository, {
      credentials: "omit",
      signal: AbortSignal.timeout(6000),
    });
    if (!response.ok) return;
    const { stargazers_count: count } = await response.json();
    if (!Number.isSafeInteger(count) || count < 0) return;
    stars = count;
    renderStars();
    localStorage.setItem(key, JSON.stringify({ count, time: Date.now() }));
  } catch {
    /* Keep the repository link and last known count available offline. */
  }
}
const formats = () => [
  [".appimage", t("AppImage · Portátil", "AppImage · Portable")],
  [".deb", t("DEB · Debian y Ubuntu", "DEB · Debian and Ubuntu")],
  [".rpm", "RPM · Fedora"],
  [".tar.gz", t("TAR.GZ · Archivo comprimido", "TAR.GZ · Archive")],
];

async function development(): Promise<Release> {
  const response = await fetch("./downloads/files.json", { cache: "no-store" });
  if (!response.ok) throw new Error("Missing local manifest");
  type HostedFile = { name: string; size: number; path: string };
  const manifest: HostedFile[] | { published: boolean; version: string; prerelease: boolean; files: HostedFile[] } =
    await response.json();
  const hosted = !Array.isArray(manifest) && manifest.published === true;
  const entries = Array.isArray(manifest) ? manifest : manifest.files;
  if (!Array.isArray(entries)) throw new Error("Invalid release manifest");
  const files = entries.map((f) => ({
    ...f,
    url: "./downloads/" + encodeURIComponent(f.path),
  }));
  if (!files.length) throw new Error("No packages");
  return {
    get version() {
      if (hosted && !Array.isArray(manifest)) {
        return manifest.version + (manifest.prerelease ? t(" · Versión candidata", " · Release candidate") : "");
      }
      return t("Desarrollo local · Sin firmar", "Local development build · Unsigned");
    },
    local: !hosted,
    hosted,
    tag: hosted && !Array.isArray(manifest) ? manifest.version : undefined,
    page: releases,
    files: [
      ...files,
      { name: "SHA256SUMS", size: 0, url: "./downloads/SHA256SUMS" },
    ],
  };
}

const numberLabel = (value: number) => value.toLocaleString(document.documentElement.lang);
function render(platform: string, release?: Release, warning = "") {
  const container = document.querySelector("#files")!;
  document.querySelector("#platform")!.textContent = [
    platform,
    release?.hosted ? release.version : undefined,
  ]
    .filter(Boolean)
    .join(" · ");
  container.replaceChildren();
  function link(url: string, label: string, download?: string) {
    const a = document.createElement("a");
    a.href = url;
    if (download) a.download = download;
    a.textContent = label;
    container.append(a);
    return a;
  }
  if (warning) container.append(warning);
  if (!release) container.append(t("No hay paquetes de Linux verificados.", "No verified Linux packages."));
  if (release) {
    const title = document.createElement("h3");
    title.textContent = release.version + (release.prerelease ? t(" · Versión candidata", " · Release candidate") : "");
    container.append(title);
    let count = 0;
    for (const [suffix, label] of formats()) {
      const file = release.files.find(
        ({ name }) => linuxPackage(name, suffix),
      );
      if (!file) continue;
      const entry = link(
        file.url,
        label + " ↓ " + (file.size / 1048576).toFixed(1) + " MiB",
        file.name,
      );
      if (file.downloadCount !== undefined) githubBadge(entry, file);
      count++;
    }
    const sources = release.files.find((f) => /-appimage-runtime-sources\.tar\.xz$/i.test(f.name));
    if (sources) link(sources.url, t("Fuentes del runtime AppImage", "AppImage runtime source"), sources.name);
    const sums = release.files.find((f) =>
      /^sha256sums?(\.txt)?$/i.test(f.name),
    );
    if (count && sums)
      link(
        sums.url,
        t("Verificar archivos · SHA-256", "Verify files · SHA-256"),
        sums.name,
      );
    if (!count)
      container.append(
        t(
          "Esta versión no incluye paquetes compatibles para Linux x86‑64.",
          "This release has no compatible Linux x86‑64 packages.",
        ),
      );
  }
  link(
    release?.page ?? releases,
    t("Ver en GitHub Releases ↗", "View on GitHub Releases ↗"),
  );
}

function githubBadge(entry: HTMLAnchorElement, file: PackageFile) {
  if (file.downloadCount === undefined) return;
  const badge = document.createElement("small");
  badge.className = "download-format-count";
  badge.textContent = t(
    "Descargas en GitHub: " + numberLabel(file.downloadCount),
    "GitHub downloads: " + numberLabel(file.downloadCount),
  );
  entry.append(badge);
}

function renderWindows(release?: Release, failed = false, queried = false) {
  const content = document.querySelector<HTMLElement>("#windows-files")!;
  content.replaceChildren();
  const label = document.querySelector<HTMLElement>("#windows-status")!;
  const file = release?.files.find((f) => windowsInstaller(f.name));
  if (!release || !file) {
    label.textContent = t("x64 · Consultar disponibilidad", "x64 · Check availability");
    content.textContent = !queried ? t("Buscando paquetes…", "Checking for packages…") : failed
      ? t("No se pudo verificar un instalador público.", "Could not verify a public installer.")
      : t("No hay un instalador público verificado aún.", "No verified public installer yet.");
    return;
  }
  label.textContent = release.prerelease ? t("x64 · Versión candidata", "x64 · Release candidate") : t("x64 · Disponible", "x64 · Available");
  const title = document.createElement("span");
  title.textContent = release.version;
  content.append(title);
  const a = document.createElement("a");
  a.href = file.url;
  a.textContent = t("Instalador de Windows x64", "Windows x64 installer") + " · " + (file.size/1048576).toFixed(1) + " MiB";
  githubBadge(a, file);
  content.append(a);
  const sums = release.files.find((f) => /^sha256sums?(\.txt)?$/i.test(f.name));
  if (sums) {
    const check = document.createElement("a");
    check.href = sums.url;
    check.textContent = t("Verificar archivo · SHA-256", "Verify file · SHA-256");
    content.append(check);
  }
  const page = document.createElement("a");
  page.href = release.page;
  page.textContent = t("Ver versión en GitHub ↗", "View release on GitHub ↗");
  content.append(page);
}

export function setupDownloads(platform: (windowsAvailable: boolean) => string, preferred?: "windows" | "linux") {
  const dialog = document.querySelector("dialog")!;
  const windowsSection = document.querySelector<HTMLElement>("#windows-download-section")!;
  const linuxSection = document.querySelector<HTMLElement>("#linux-download-section")!;
  if (preferred === "linux") dialog.insertBefore(linuxSection, windowsSection);
  const recommended = preferred === "windows" ? windowsSection : preferred === "linux" ? linuxSection : undefined;
  const marker = document.createElement("small");
  marker.className = "download-recommended";
  recommended?.prepend(marker);
  let current: Release | undefined;
  let windows: Release | undefined;
  let checked = 0;
  let loading = false;
  let queried = false;
  let failure: "missing" | "network" | undefined;
  function update() {
    marker.textContent = t("Recomendado para tu sistema", "Recommended for your system");
    const message = platform(Boolean(windows));
    renderWindows(windows, Boolean(failure), queried);
    if (!queried && !current) {
      document.querySelector("#platform")!.textContent = message;
      document.querySelector("#files")!.textContent = t(
        "Buscando paquetes…",
        "Checking for packages…",
      );
      return;
    }
    const warning =
      failure === "missing"
        ? t(
            "GitHub no muestra paquetes públicos compatibles.",
            "No compatible public packages found on GitHub.",
          )
        : failure
          ? t("No se pudo consultar GitHub.", "Could not reach GitHub.")
          : "";
    render(message, current, warning);
  }
  update();
  document.addEventListener("soundaven-language", update);
  async function refresh() {
    if (loading || document.hidden || Date.now() - checked < 60000) return;
    loading = true;
    try {
      const local = await development().catch(() => undefined);
      const available = await publicReleases();
      current = available.linux ?? local;
      windows = available.windows;
      failure = current || windows ? undefined : "missing";
    } catch (error) {
      const missing = error instanceof Error && error.message === "404";
      // Don't advertise cached GitHub links when the public API no longer verifies them.
      current = await development().catch(() => undefined);
      windows = undefined;
      failure = current?.hosted ? undefined : missing ? "missing" : "network";
    } finally {
      queried = true;
      update();
      checked = Date.now();
      loading = false;
    }
  }
  document.querySelectorAll("[data-open]").forEach((button) =>
    button.addEventListener("click", () => {
      dialog.showModal();
      refresh();

    }),
  );
  refresh();

  document.addEventListener("visibilitychange", refresh);
  window.setInterval(refresh, 5 * 60000);
}
