export const repository = "https://api.github.com/repos/JoseVale99/SoundAven";
export const releases = "https://github.com/JoseVale99/SoundAven/releases";

export interface PackageFile {
  name: string;
  size: number;
  url: string;
  downloadCount?: number;
}
export interface Release {
  version: string;
  files: PackageFile[];
  page: string;
  local?: boolean;
  hosted?: boolean;
  tag?: string;
  prerelease?: boolean;
}

export const linuxSuffixes = [".appimage", ".deb", ".rpm", ".tar.gz"] as const;
export function linuxPackage(name: string, suffix: string) {
  return /^soundaven[-_.]/i.test(name)
    && /[-_.](x86[_-]64|amd64|x64)[-_.]/i.test(name)
    && !/debug|symbols|macos|darwin|windows|sources/i.test(name)
    && name.toLowerCase().endsWith(suffix);
}
export function windowsInstaller(name: string) {
  return /^soundaven[-_.]/i.test(name)
    && /[-_.](x86[_-]64|amd64|x64)[-_.]/i.test(name)
    && (/installer|setup/i.test(name) || /^soundaven-\d+\.\d+\.\d+(?:-rc\d+)?-windows-x64\.exe$/i.test(name))
    && !/debug|symbols|lab|test|unsigned|arm64/i.test(name)
    && /\.(exe|msi)$/i.test(name);
}

function safeAsset(raw: unknown, tag: string): PackageFile | undefined {
  if (!raw || typeof raw !== "object") return;
  const a = raw as Record<string, unknown>;
  if (typeof a.name !== "string" || !/^[a-z0-9._-]+$/i.test(a.name)
      || a.state !== "uploaded" || !Number.isSafeInteger(a.size) || Number(a.size) <= 0
      || typeof a.browser_download_url !== "string") return;
  const url = releases + "/download/" + encodeURIComponent(tag) + "/" + encodeURIComponent(a.name);
  if (a.browser_download_url !== url) return;
  return { name: a.name, size: Number(a.size), url,
    downloadCount: Number.isSafeInteger(a.download_count) && Number(a.download_count) >= 0
      ? Number(a.download_count) : undefined };
}

export function discoverReleases(raw: unknown): { linux?: Release; windows?: Release } {
  if (!Array.isArray(raw)) throw new Error("Invalid GitHub releases");
  const candidates: { release: Release; version: number[] }[] = [];
  for (const value of raw) {
    if (!value || typeof value !== "object") continue;
    const r = value as Record<string, unknown>;
    if (r.draft !== false || typeof r.prerelease !== "boolean" || typeof r.tag_name !== "string"
      || !Array.isArray(r.assets)) continue;
    // Stable releases or explicitly versioned release candidates only.
    const match = /^v?(\d+)\.(\d+)\.(\d+)(?:-rc(\d+))?$/.exec(r.tag_name);
    if (!match || Boolean(match[4]) !== r.prerelease) continue;
    const tag = r.tag_name;
    const files = r.assets.flatMap((a) => { const file = safeAsset(a, tag); return file ? [file] : []; });
    candidates.push({ release: { version: tag, tag, prerelease: r.prerelease, page: releases + "/tag/" + encodeURIComponent(tag), files },
      version: [Number(match[1]), Number(match[2]), Number(match[3]), match[4] ? Number(match[4]) : Infinity] });
  }
  candidates.sort((a,b) => {
    const stable = Number(a.release.prerelease) - Number(b.release.prerelease);
    if (stable) return stable;
    for (let i=0; i<4; i++) if (a.version[i] !== b.version[i]) return b.version[i]-a.version[i];
    return 0;
  });
  const linux = candidates.find(({release}) => linuxSuffixes.some(suffix => release.files.some(f => linuxPackage(f.name, suffix))))?.release;
  // A consolidated release may carry an independently validated Linux build.
  const build = linux?.files.find(f => linuxPackage(f.name, ".appimage"))?.name.match(/^soundaven[-_](\d+\.\d+\.\d+(?:-rc\d+)?)[-_]/i)?.[1];
  return {
    linux: linux && build ? { ...linux, version: "v" + build } : linux,
    windows: candidates.find(({release}) => release.files.some(f => windowsInstaller(f.name)))?.release,
  };
}

export async function publicReleases() {
  const response = await fetch(repository + "/releases?per_page=100", {
    credentials: "omit", cache: "no-store", signal: AbortSignal.timeout(8000),
  });
  if (!response.ok) throw new Error(String(response.status));
  return discoverReleases(await response.json());
}
