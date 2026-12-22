import { mkdir, readFile, writeFile, rm } from "node:fs/promises";
import { createHash } from "node:crypto";

const output = "public/downloads";
const manifest = await readFile("../target/dist/SHA256SUMS", "utf8").catch(
  (error) => {
    if (error.code !== "ENOENT") throw error;
    return "";
  },
);
const files = [];
await rm(output, { recursive: true, force: true });
await mkdir(output);
for (const line of manifest.trim().split("\n").filter(Boolean)) {
  const [digest, name] = line.split(/\s+/);
  if (
    !/^timbryx[-_][\w.~+-]+(amd64|x86_64)\.(deb|rpm|tar\.gz|AppImage)$/.test(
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
