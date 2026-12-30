import { test } from "node:test";
import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { mkdtemp, mkdir, readFile, readdir, rm, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { stagePublished, verifyManifest } from "../stage-published.mjs";

const bytes = Buffer.from("synthetic fixture");
const sha256 = createHash("sha256").update(bytes).digest("hex");
const names = [
  "soundaven-0.1.0-0.rc1.x86_64.rpm",
  "soundaven_0.1.0-rc1_amd64.deb",
  "soundaven-0.1.0-rc1-x86_64.AppImage",
  "soundaven-0.1.0-rc1-x86_64.tar.gz",
  "soundaven-0.1.0-rc1-appimage-runtime-sources.tar.xz",
];
const manifest = {tag:"v0.1.0-rc1",prerelease:true,files:names.map(name=>({name,size:bytes.length,sha256}))};

test("approved release staging copies only checked Linux assets and publishes their hashes", async () => {
  const root = await mkdtemp(join(tmpdir(),"soundaven-release-test-"));
  try {
    const input = join(root,"input"), output=join(root,"output");
    await mkdir(input);
    for (const name of names) await writeFile(join(input,name),bytes);
    await writeFile(join(input,"unapproved.exe"),bytes);
    await stagePublished(manifest,input,output);
    const listing=JSON.parse(await readFile(join(output,"files.json"),"utf8"));
    assert.equal(listing.published,true);
    assert.equal(listing.prerelease,true);
    assert.equal(listing.files.length,5);
    assert.equal(listing.files.find((f: { name:string })=>f.name.endsWith(".tar.gz")).path.endsWith(".bin"),true);
    assert.equal((await readdir(output)).length,7);
    for (const file of listing.files) assert.deepEqual(await readFile(join(output,file.path)),bytes);
  } finally { await rm(root,{recursive:true,force:true}); }
});
test("staging rejects changed files and unapproved paths or driver assets", async () => {
  assert.throws(()=>verifyManifest({...manifest,files:[{...manifest.files[0],name:"../../private.rpm"},...manifest.files.slice(1)]}));
  assert.throws(()=>verifyManifest({...manifest,files:[{...manifest.files[0],name:"soundaven-windows-x86_64.rpm"},...manifest.files.slice(1)]}));
  const root=await mkdtemp(join(tmpdir(),"soundaven-release-test-"));
  try {
    for(const name of names) await writeFile(join(root,name),bytes);
    await writeFile(join(root,names[0]),Buffer.from("changed"));
    await assert.rejects(stagePublished(manifest,root,join(root,"public")),/Release asset mismatch/);
    assert.equal((await readdir(root)).includes("public"),false);
  } finally { await rm(root,{recursive:true,force:true}); }
});
