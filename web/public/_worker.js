// Pages only invokes this Worker for the two routes in _routes.json.
// Static files are served without waiting on the database.
const formats = ["appimage", "deb", "rpm", "tar.gz"];
const validVersion = /^v\d+\.\d+\.\d+(?:-[\w.-]+)?$/;
const upsert = `INSERT INTO download_counts (version, format, count)
VALUES (?1, ?2, 1)
ON CONFLICT(version, format) DO UPDATE SET count = count + 1`;

export function countableRequest(request, response) {
  if (request.method !== "GET" || ![200, 206].includes(response.status)) return false;
  if (response.headers.get("content-type")?.includes("text/html")) return false;
  if (/prefetch|prerender/i.test(
    (request.headers.get("purpose") || "") + (request.headers.get("sec-purpose") || "")
  )) return false;
  const range = request.headers.get("range");
  // Resumed or parallel nonzero ranges are not new transfer starts.
  if (range && !/^bytes=0-\d*$/i.test(range.trim())) return false;
  if (response.status === 206) {
    // A one-byte range is often a size/availability probe, not a transfer.
    const contentRange = /^bytes 0-(\d+)\/(\d+)$/i.exec(response.headers.get("content-range") || "");
    if (!range || !contentRange || Number(contentRange[1]) + 1 < Math.min(65536, Number(contentRange[2]))) return false;
  }
  return response.status === 200 || !!range;
}

export function packageFormat(name) {
  if (typeof name !== "string" || !/^(soundaven|timbryx)[-_.]/i.test(name)
      || !/[-_.](x86[_-]64|amd64|x64)[-_.]/i.test(name)) return null;
  return formats.find(format => name.toLowerCase().endsWith("." + format)) || null;
}

// The bundled manifest is the single source of truth for permissible names.
// No caller-supplied version, format, IP, user-agent or identifier enters D1.
async function recordDownload(request, env) {
  if (!env.DOWNLOADS_DB) return;
  const pathname = new URL(request.url).pathname;
  if (!pathname.startsWith("/downloads/")) return;
  let path;
  try { path = decodeURIComponent(pathname.slice("/downloads/".length)); }
  catch { return; }
  const response = await env.ASSETS.fetch(new URL("/downloads/files.json", request.url));
  if (!response.ok) return;
  const manifest = await response.json();
  if (!manifest.published || !validVersion.test(manifest.version) || !Array.isArray(manifest.files)) return;
  const file = manifest.files.find(file => file.path === path);
  const format = file && packageFormat(file.name);
  if (!format) return;
  await env.DOWNLOADS_DB.prepare(upsert).bind(manifest.version, format).run();
}

async function readCounts(env) {
  if (!env.DOWNLOADS_DB) return new Response(null, {status:503});
  try {
    const { results } = await env.DOWNLOADS_DB.prepare(
      "SELECT version, format, count FROM download_counts"
    ).all();
    let total = 0;
    const versions = {};
    for (const row of results) {
      if (!validVersion.test(row.version) || !formats.includes(row.format)
          || !Number.isSafeInteger(row.count) || row.count < 0) continue;
      versions[row.version] ??= {};
      versions[row.version][row.format] = row.count;
      total += row.count;
    }
    return Response.json({ total, versions, metric:"download_starts" }, {
      headers:{"Cache-Control":"public, max-age=15", "X-Content-Type-Options":"nosniff"},
    });
  } catch {
    // Unavailable is different from zero.
    return new Response(null,{status:503,headers:{"Cache-Control":"no-store"}});
  }
}

// Preserve previously shared Pages URLs without duplicating assets or counters.
async function githubRedirect(request, env) {
  if (!["GET", "HEAD"].includes(request.method)) return null;
  try {
    const path = decodeURIComponent(new URL(request.url).pathname.slice("/downloads/".length));
    const response = await env.ASSETS.fetch(new URL("/downloads/github-links.json", request.url));
    if (!response.ok || !response.headers.get("content-type")?.includes("application/json")) return null;
    const links = await response.json();
    if (!validVersion.test(links.tag) || !Array.isArray(links.files)) return null;
    const file = links.files.find(f => f.path === path);
    if (!file || !/^[a-z0-9._-]+$/i.test(file.name) || !/^soundaven[-_.]/i.test(file.name)) return null;
    return Response.redirect("https://github.com/JoseVale99/SoundAven/releases/download/" +
      encodeURIComponent(links.tag) + "/" + encodeURIComponent(file.name), 302);
  } catch { return null; }
}

export default {
  async fetch(request, env, ctx) {
    const path = new URL(request.url).pathname;
    if (path === "/api/download-counts") {
      if (request.method !== "GET") return new Response(null,{status:405,headers:{Allow:"GET"}});
      return readCounts(env);
    }
    if (path.startsWith("/downloads/") && path !== "/downloads/github-links.json") {
      const redirect = await githubRedirect(request, env);
      if (redirect) return redirect;
    }
    const response = await env.ASSETS.fetch(request);
    if (path.startsWith("/downloads/") && countableRequest(request,response) && env.DOWNLOADS_DB) {
      ctx.waitUntil(recordDownload(request,env).catch(() => {
        // Database trouble must never interrupt or block a download.
        console.warn("Download metric unavailable");
      }));
    }
    return response;
  },
};
