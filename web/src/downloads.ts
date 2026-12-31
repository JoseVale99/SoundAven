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

interface DownloadCounts {
  total: number;
  versions: Record<string, Record<string, number>>;
}
const numberLabel = (value: number) => value.toLocaleString(document.documentElement.lang);
function countText(value: number) {
  return value === 1
    ? t("1 descarga iniciada", "1 download started")
    : t(numberLabel(value) + " descargas iniciadas", numberLabel(value) + " downloads started");
}

function render(platform: string, release?: Release, warning = "", stats?: DownloadCounts) {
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
    if (stats && release.hosted && release.tag) {
      const summary = document.createElement("small");
      summary.className = "download-version-count";
      summary.id = "download-version-count";
      container.append(summary);
    }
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
      if (release.hosted) {
        entry.dataset.downloadFormat = suffix.slice(1);
        const badge = document.createElement("small");
        badge.className = "download-format-count";
        badge.hidden = true;
        entry.append(badge);
      }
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

export function setupDownloads(platform: (windowsAvailable: boolean) => string) {
  const dialog = document.querySelector("dialog")!;
  let current: Release | undefined;
  let windows: Release | undefined;
  let stats: DownloadCounts | undefined;
  let countsLoading = false;
  let countsChecked = 0;
  const total = document.createElement("small");
  total.id = "download-total";
  total.className = "download-total";
  total.hidden = true;
  document.querySelector(".platforms")?.after(total);
  function reflectCounts() {
    if (!stats) return;
    total.hidden = false;
    total.textContent = t("Paquetes alojados en Cloudflare: ", "Cloudflare-hosted packages: ") + countText(stats.total);
    if (!current?.hosted || !current.tag) return;
    const values = stats.versions[current.tag] || {};
    const versionCount = Object.values(values).reduce((sum, count) => sum + count, 0);
    let summary = document.querySelector<HTMLElement>("#download-version-count");
    if (!summary) {
      summary = document.createElement("small");
      summary.id = "download-version-count";
      summary.className = "download-version-count";
      document.querySelector("#files h3")?.after(summary);
    }
    summary.textContent = countText(versionCount) + t(" de esta versión", " for this version");
    document.querySelectorAll<HTMLElement>("#files a[data-download-format]").forEach(entry => {
      const badge = entry.querySelector<HTMLElement>(".download-format-count");
      if (badge) {
        badge.textContent = countText(values[entry.dataset.downloadFormat!] || 0);
        badge.hidden = false;
      }
    });
  }
  async function refreshCounts(force = false) {
    if (countsLoading || document.hidden || (!force && Date.now()-countsChecked < 30000)) return;
    countsLoading = true;
    try {
      const r = await fetch("./api/download-counts", {signal:AbortSignal.timeout(5000)});
      if (!r.ok) return;
      const data: DownloadCounts = await r.json();
      if (!Number.isSafeInteger(data.total) || data.total < 0
          || !data.versions || typeof data.versions !== "object") return;
      stats = data;
      reflectCounts();
    } catch {
      // Never block the download dialog or invent a total.
    } finally {
      countsLoading = false;
      countsChecked = Date.now();
    }
  }
  let checked = 0;
  let loading = false;
  let queried = false;
  let failure: "missing" | "network" | undefined;
  function update() {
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
    render(
      message,
      current,
      warning,
      stats,
    );
    reflectCounts();
  }
  update();
  document.addEventListener("soundaven-language", () => { update(); reflectCounts(); });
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
      void refreshCounts();
    }),
  );
  refresh();
  void refreshCounts();
  // Refresh the displayed total after initiating a download. The counter itself
  // is written only by the server; a browser click is not a write.
  dialog.addEventListener("click", (event) => {
    if (event.target instanceof Element && event.target.closest("a[data-download-format]")) {
      window.setTimeout(() => void refreshCounts(true), 1800);
    }
  });
  document.addEventListener("visibilitychange", () => { refresh(); void refreshCounts(); });
  window.setInterval(refresh, 5 * 60000);
  window.setInterval(() => { if (dialog.open) void refreshCounts(); }, 30000);
}
