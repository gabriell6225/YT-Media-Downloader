import { readFileSync, writeFileSync, mkdirSync, copyFileSync } from "node:fs";
import { createHash } from "node:crypto";
import { strict as assert } from "node:assert";

const repo = "gabriell6225/YT-Media-Downloader";
const version = JSON.parse(readFileSync("package.json")).version;
const product = "YT-Media-Downloader-" + version;
const setup = product + "-windows-x64-setup.exe";
const portable = product + "-portable-windows-x64.zip";
const sha = file => createHash("sha256").update(readFileSync(file)).digest("hex");
const output = file => "publish/" + file;

function guard() {
  assert.equal(process.env.GITHUB_REPOSITORY, repo);
  assert.equal(process.env.GITHUB_REF, "refs/heads/main");
  assert.equal(process.env.VISIBILITY, "public");
  assert.equal(process.env.REQUESTED_VERSION, version);
  assert.match(version, /^[1-9]\d*\.(0|[1-9]\d*)\.(0|[1-9]\d*)$/);
  assert.equal(JSON.parse(readFileSync("src-tauri/tauri.conf.json")).version, version);
  assert.equal(JSON.parse(readFileSync("package-lock.json")).version, version);
  assert.equal(readFileSync("src-tauri/Cargo.toml", "utf8").match(/^version = "([^"]+)"/m)?.[1], version);
  const past = JSON.parse(readFileSync("versions.json", "utf8"));
  for (const tag of past) {
    assert.notEqual(tag, "v" + version, "Release already exists");
    if (!/^v\d+\.\d+\.\d+$/.test(tag)) continue;
    const previous = tag.slice(1).split(".").map(Number);
    const diff = version.split(".").map((n, i) => Number(n) - previous[i]);
    assert.ok(diff.find(n => n !== 0) > 0, "Version must increase");
  }
}

function stage() {
  const sums = readFileSync("artifacts/SHA256SUMS.txt", "utf8").trim().split(/\r?\n/);
  mkdirSync("publish");
  for (const file of [setup, portable]) {
    const src = file === setup ? product + "-candidate-windows-x64-setup.exe" : portable;
    const digest = sha("artifacts/" + src);
    assert.ok(sums.includes(digest + "  " + src), "Checksum mismatch for " + src);
    copyFileSync("artifacts/" + src, output(file));
  }
}

function manifest() {
  const signature = readFileSync(output(setup) + ".sig", "utf8").trim();
  assert.match(signature, /^[a-zA-Z0-9+/]+={0,2}$/);
  const url = "https://github.com/" + repo + "/releases/download/v" + version + "/" + setup;
  const info = {
    version, pub_date: new Date().toISOString(),
    notes: "YT-Media-Downloader " + version + " para Windows x64. Consulte as notas no GitHub Releases.",
    platforms: { "windows-x86_64": { url, signature } },
  };
  writeFileSync(output("latest.json"), JSON.stringify(info, null, 2) + "\n");
  const sums = [setup, portable, setup + ".sig", "latest.json"].map(f => sha(output(f)) + "  " + f);
  writeFileSync(output("SHA256SUMS.txt"), sums.join("\n") + "\n");
}

switch (process.argv[2]) {
  case "guard": guard(); break;
  case "stage": stage(); break;
  case "manifest": manifest(); break;
  default: throw new Error("Expected guard, stage or manifest");
}
