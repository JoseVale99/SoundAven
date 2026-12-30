import buildStars from "./stars.generated";
import { t } from "./preferences";
const repo = "JoseVale99/SoundAven";
const releases = `https://github.com/${repo}/releases`;
const repository = `https://api.github.com/repos/${repo}`;
const endpoint = repository + "/releases/latest";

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

interface PackageFile {
  name: string;
  size: number;
  url: string;
}
interface Release {
  version: string;
  files: PackageFile[];
  page: string;
  local?: boolean;
  hosted?: boolean;
}
interface Asset {
  name: string;
  size: number;
  state: string;
  browser_download_url: string;
}

async function latest(): Promise<Release> {
  const response = await fetch(endpoint, {
    cache: "no-store",
    signal: AbortSignal.timeout(8000),
  });
  if (!response.ok) throw new Error(String(response.status));
  const data = await response.json();
  if (
    !data.tag_name ||
    data.draft ||
    data.prerelease ||
    !Array.isArray(data.assets)
  ) {
    throw new Error("Invalid release");
  }
  // Prefer SoundAven builds if a release also contains legacy packages.
  const files = (data.assets as Asset[])
    .filter(
      (a) =>
        a.state === "uploaded" &&
        a.size > 0 &&
        a.browser_download_url.startsWith(releases + "/download/"),
    )
    .map((a) => ({ name: a.name, size: a.size, url: a.browser_download_url }))
    .sort(
      (a, b) =>
        Number(/^soundaven[-_.]/i.test(b.name)) -
        Number(/^soundaven[-_.]/i.test(a.name)),
    );
  return {
    version: data.tag_name.replace(/timbryx/gi, "SoundAven"),
    files,
    page: releases + "/tag/" + encodeURIComponent(data.tag_name),
  };
}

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
    page: releases,
    files: [
      ...files,
      { name: "SHA256SUMS", size: 0, url: "./downloads/SHA256SUMS" },
    ],
  };
}

function render(platform: string, release?: Release, warning = "") {
  const container = document.querySelector("#files")!;
  document.querySelector("#platform")!.textContent = [
    platform,
    release?.version,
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
  }
  if (warning) container.append(warning);
  if (release) {
    const title = document.createElement("h3");
    title.textContent = release.version;
    container.append(title);
    let count = 0;
    for (const [suffix, label] of formats()) {
      const file = release.files.find(
        ({ name }) =>
          /^(soundaven|timbryx)[-_.]/i.test(name) &&
          /[-_.](x86[_-]64|amd64|x64)[-_.]/i.test(name) &&
          !/debug|symbols|macos|darwin|windows/i.test(name) &&
          name.toLowerCase().endsWith(suffix),
      );
      if (!file) continue;
      link(
        file.url,
        label + " ↓ " + (file.size / 1048576).toFixed(1) + " MiB",
        file.name,
      );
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

export function setupDownloads(platform: () => string) {
  const dialog = document.querySelector("dialog")!;
  let current: Release | undefined;
  let checked = 0;
  let loading = false;
  let failure: "missing" | "network" | undefined;
  function update() {
    const message = platform();
    if (!failure && !current) {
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
            "GitHub no muestra una versión estable pública.",
            "No public stable release found on GitHub.",
          )
        : failure
          ? t("No se pudo consultar GitHub.", "Could not reach GitHub.")
          : "";
    render(
      message,
      current,
      warning +
        (failure && current && !current.local
          ? t(" Última versión consultada.", " Showing the last known release.")
          : ""),
    );
  }
  update();
  document.addEventListener("soundaven-language", update);
  async function refresh() {
    if (loading || document.hidden || Date.now() - checked < 60000) return;
    loading = true;
    try {
      const local = await development().catch(() => undefined);
      current = local?.hosted ? local : await latest();
      failure = undefined;
    } catch (error) {
      const missing = error instanceof Error && error.message === "404";
      if (!current) current = await development().catch(() => undefined);
      failure = current?.hosted ? undefined : missing ? "missing" : "network";
    } finally {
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
