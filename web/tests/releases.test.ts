import { test } from "node:test";
import assert from "node:assert/strict";
import { discoverReleases, releases } from "../src/releases.ts";

const asset = (tag: string, name: string, count = 7) => ({
  name, state: "uploaded", size: 12345, download_count: count,
  browser_download_url: releases + "/download/" + tag + "/" + name,
});
const release = (tag: string, names: string[], prerelease = true) => ({
  tag_name: tag, draft: false, prerelease,
  assets: names.map(name => asset(tag, name)),
});
const windows = "SoundAven-0.1.0-rc3-Windows-x64.exe";
const linux = "soundaven-0.1.0-rc2-x86_64.AppImage";

test("independently finds Windows rc3 and Linux rc2 with original GitHub counts", () => {
  const data = discoverReleases([release("v0.1.0-rc3", [windows]), release("v0.1.0-rc2", [linux])]);
  assert.equal(data.windows?.tag, "v0.1.0-rc3");
  assert.equal(data.linux?.tag, "v0.1.0-rc2");
  assert.equal(data.windows?.files[0].downloadCount, 7);
  assert.equal(data.linux?.files[0].url, releases + "/download/v0.1.0-rc2/" + linux);
});

test("stable compatible package preferred to RC; drafts and non-RC previews ignored", () => {
  const stable = "soundaven-0.1.0-x86_64.AppImage";
  const result = discoverReleases([
    release("v1.0.0-beta1", [linux]),
    {...release("v1.1.0-rc1", [linux]), draft: true},
    release("v0.1.0-rc2", [linux]),
    release("v0.1.0", [stable], false),
  ]);
  assert.equal(result.linux?.tag, "v0.1.0");
  assert.equal(result.windows, undefined);
});

test("rejects incompatible architecture, laboratory builds and foreign/mismatched asset paths", () => {
  const data = release("v0.1.0-rc3", [windows]);
  data.assets[0].browser_download_url = "https://github.com/other/repo/releases/download/v0.1.0-rc3/" + windows;
  const bad = release("v0.1.0-rc3", ["soundaven-lab-windows-x64-setup.exe", "soundaven-0.1.0-rc3-aarch64.AppImage", "soundaven-0.1.0-rc3-arm64-setup.exe"]);
  assert.deepEqual(discoverReleases([data, bad]), {linux: undefined, windows: undefined});
  data.assets[0].browser_download_url = releases + "/download/v0.1.0-rc2/" + windows;
  assert.equal(discoverReleases([data]).windows, undefined);
});

test("missing or malformed counts remain unavailable, not fabricated", () => {
 const data = release("v0.1.0-rc3", [windows]);
 data.assets[0].download_count = -1;
 assert.equal(discoverReleases([data]).windows?.files[0].downloadCount, undefined);
 assert.throws(() => discoverReleases({}));
});

test("unified release selects both platforms while retaining actual Linux build version", () => {
  const data = discoverReleases([release("v0.1.0-rc3", [windows, linux]), release("v0.1.0-rc2", [linux])]);
  assert.equal(data.windows?.tag, "v0.1.0-rc3");
  assert.equal(data.linux?.tag, "v0.1.0-rc3");
  assert.equal(data.linux?.version, "v0.1.0-rc2");
  assert.equal(data.linux?.files.find(f=>f.name===linux)?.url, releases + "/download/v0.1.0-rc3/" + linux);
});