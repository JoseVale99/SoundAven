// Publish only explicitly approved release assets, never local builds or a repo root.
import { createHash } from "node:crypto";
import { execFileSync } from "node:child_process";
import { mkdir, readFile, writeFile } from "node:fs/promises";
import { basename, join } from "node:path";
import { fileURLToPath } from "node:url";

export function verifyManifest(data) {
  if (!/^v\d+\.\d+\.\d+(?:-rc\d+)?$/.test(data?.tag) ||
      typeof data.prerelease !== "boolean" || !Array.isArray(data.files)) {
    throw new Error("Invalid published Linux release");
  }
  const seen = new Set();
  const formats = new Set();
  for (const file of data.files) {
    if (typeof file.name !== "string" || basename(file.name) !== file.name ||
        seen.has(file.name) || !/^soundaven[-_][\w.~+-]+(?:\.rpm|\.deb|\.AppImage|\.tar\.gz|\.tar\.xz)$/.test(file.name) ||
        /windows|driver|debug|symbols/i.test(file.name) ||
        !/^[a-f0-9]{64}$/.test(file.sha256) ||
        !Number.isSafeInteger(file.size) || file.size <= 0 || file.size > 25 * 1024 * 1024) {
      throw new Error("Unapproved asset in Linux manifest");
    }
    const format = /-appimage-runtime-sources\.tar\.xz$/.test(file.name) ? "sources" :
      /[-_.](?:amd64|x86[_-]64)[-_.]/i.test(file.name) ?
        file.name.endsWith(".tar.gz") ? "tar" : file.name.split(".").at(-1).toLowerCase() : null;
    if (!format || formats.has(format) || !["rpm","deb","appimage","tar","sources"].includes(format)) throw new Error("Unexpected Linux asset format");
    seen.add(file.name);
    formats.add(format);
  }
  if (!["rpm","deb","appimage","tar","sources"].every((format) => formats.has(format)) || formats.size !== data.files.length) throw new Error("Missing Linux release asset");
  return data;
}

export async function stagePublished(data, input, output) {
  verifyManifest(data);
  // Validate every file before writing any public output.
  const checked = await Promise.all(data.files.map(async (file) => {
    const bytes = await readFile(join(input,file.name));
    if (bytes.length !== file.size || createHash("sha256").update(bytes).digest("hex") !== file.sha256)
      throw new Error("Release asset mismatch: " + file.name);
    return { file, bytes };
  }));
  await mkdir(output,{recursive:true});
  const files = [];
  for (const { file, bytes } of checked) {
    // Cloudflare may decode .gz responses as Content-Encoding. Keep a binary path.
    const path = file.name.endsWith(".gz") ? file.name + ".bin" : file.name;
    await writeFile(join(output,path),bytes);
    files.push({name:file.name,path,size:file.size,sha256:file.sha256});
  }
  await writeFile(join(output,"SHA256SUMS"),data.files.map(f=>f.sha256+"  "+f.name).join("\n")+"\n");
  await writeFile(join(output,"files.json"),JSON.stringify({published:true,version:data.tag,prerelease:data.prerelease,files}));
}

export async function stageGithubLinks(data, output) {
  verifyManifest(data);
  await mkdir(output,{recursive:true});
  const files = data.files.map(file => ({
    name:file.name,
    path:file.name.endsWith(".gz") ? file.name + ".bin" : file.name,
  }));
  await writeFile(join(output,"github-links.json"),JSON.stringify({tag:data.tag,files}));
  await writeFile(join(output,"SHA256SUMS"),data.files.map(f=>f.sha256+"  "+f.name).join("\n")+"\n");
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const [, , input, output, mode] = process.argv;
  const data = verifyManifest(JSON.parse(await readFile(new URL("./published-linux.json",import.meta.url),"utf8")));
  if (mode === "--github-links") { await stageGithubLinks(data,output); process.exit(0); }
  if (mode === "--fetch") {
    const repo = process.env.GITHUB_REPOSITORY;
    if (repo?.toLowerCase() !== "josevale99/soundaven") throw new Error("Unexpected release repository");
    const release = JSON.parse(execFileSync("gh",["release","view",data.tag,"--repo",repo,"--json","tagName,isDraft,isPrerelease"],{encoding:"utf8"}));
    if (release.tagName !== data.tag || release.isDraft || release.isPrerelease !== data.prerelease) throw new Error("Release not approved for publication");
    await mkdir(input,{recursive:true});
    execFileSync("gh",["release","download",data.tag,"--repo",repo,"--dir",input,...data.files.flatMap(file=>["--pattern",file.name])],{stdio:"inherit"});
  }
  await stagePublished(data,input,output);
}
