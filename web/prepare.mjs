import { execFileSync } from "node:child_process";
import { mkdir, readFile, writeFile, rm } from "node:fs/promises";
import { createHash } from "node:crypto";
import ts from "typescript";
import { buildThemeBootstrap } from "./theme-bootstrap.mjs";

const output = "public/downloads";
const includeLocal = process.argv.includes("--local-downloads");
// Public builds must never include unsigned local packages.
const manifest = includeLocal ? await readFile("../target/dist/SHA256SUMS", "utf8").catch(
  (error) => {
    if (error.code !== "ENOENT") throw error;
    return "";
  },
) : "";
const files = [];
await rm(output, { recursive: true, force: true });
await mkdir(output);
for (const line of manifest.trim().split("\n").filter(Boolean)) {
  const [digest, name] = line.split(/\s+/);
  if (
    !/^(?:soundaven|timbryx)[-_.][\w.~+-]+(amd64|x86_64)\.(deb|rpm|tar\.gz|AppImage)$/i.test(
      name,
    )
  )
    continue;
  const data = await readFile("../target/dist/" + name);
  if (createHash("sha256").update(data).digest("hex") !== digest)
    throw Error("SHA-256 incorrecto en " + name);
  // Avoid automatic Content-Encoding gzip decoding by static servers.
  const path = name.endsWith(".gz") ? name + ".bin" : name;
  await writeFile(output + "/" + path, data);
  files.push({ name, path, size: data.length });
}
await writeFile(output + "/files.json", JSON.stringify(files));
await writeFile(output + "/SHA256SUMS", manifest);

// Publish the same named palettes as the desktop gallery.
const rust = await readFile("../src/look.rs", "utf8");
const styles = rust.match(
  /pub const STYLES:[^=]*;\s*(\d+)\]\s*=\s*\[([\s\S]*?)\n\];/,
);
const themes = Array.from(
  (styles?.[2] ?? "").matchAll(
    /\(\s*"([^"]+)",\s*\[\s*"(#\w{6})",\s*"(#\w{6})",\s*"(#\w{6})"\s*\]\s*\)/g,
  ),
  ([, name, bg, text, accent]) => ({ name, bg, text, accent }),
);
if (!themes.length || themes.length !== Number(styles?.[1]))
  throw Error("Incomplete theme gallery");
await writeFile(
  "src/palettes.generated.ts",
  "export default " + JSON.stringify(themes) + ";\n",
);

// Precompute both browser variants of each palette before any HTML is painted.
// Transpile the shared TypeScript without relying on Node's experimental TS loader.
const paletteSource = await readFile("src/palette.ts", "utf8");
const { outputText } = ts.transpileModule(paletteSource, {
  compilerOptions: { target: ts.ScriptTarget.ES2022, module: ts.ModuleKind.ESNext },
});
const { webPalette } = await import("data:text/javascript;base64," + Buffer.from(outputText).toString("base64"));
await writeFile("public/theme-init.js", buildThemeBootstrap(themes, webPalette));

// Only the public-facing count goes into the bundle. GitHub CLI is optional.
const snapshot = "src/stars.generated.ts";
try {
  const count = execFileSync(
    "gh",
    [
      "repo",
      "view",
      "JoseVale99/SoundAven",
      "--json",
      "stargazerCount",
      "--jq",
      ".stargazerCount",
    ],
    { encoding: "utf8", timeout: 4000, stdio: ["ignore", "pipe", "ignore"] },
  ).trim();
  if (!/^\d+$/.test(count)) throw Error("Invalid star count");
  await writeFile(snapshot, "export default " + count + ";\n");
} catch {
  // Preserve a previously verified count during offline builds.
  await writeFile(snapshot, "export default undefined;\n", {
    flag: "wx",
  }).catch((error) => {
    if (error.code !== "EEXIST") throw error;
  });
}
