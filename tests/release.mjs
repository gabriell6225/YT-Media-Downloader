import { strict as assert } from "node:assert";
import { createHash } from "node:crypto";
import { execFileSync } from "node:child_process";
import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";

const root = mkdtempSync(join(tmpdir(), "ytm-release-"));
const write = (file, data) => writeFileSync(join(root, file), data);
const read = name => readFileSync(join(root, "publish", name), "utf8");
const env = {
  GITHUB_REPOSITORY: "gabriell6225/YT-Media-Downloader",
  GITHUB_REF: "refs/heads/main", REQUESTED_VERSION: "1.0.0", VISIBILITY: "public",
};
function run(step, vars = {}) {
  execFileSync(process.execPath, [resolve("packaging/release.mjs"), step], {
    cwd: root, stdio: "pipe", env: { ...process.env, ...env, ...vars },
  });
}
try {
  for (const folder of ["src-tauri", "artifacts"]) mkdirSync(join(root, folder));
  function metadata(version) {
    for (const file of ["package.json", "package-lock.json", "src-tauri/tauri.conf.json"])
      write(file, JSON.stringify({ version }));
    write("src-tauri/Cargo.toml", 'version = "' + version + '"');
  }
  metadata("0.9.9");
  write("versions.json", "[]");
  assert.throws(() => run("guard", { REQUESTED_VERSION: "0.9.9" }));
  metadata("1.0.0");
  for (const bad of [{ VISIBILITY: "private" }, { GITHUB_REF: "refs/heads/candidate/v0.9.9" },
    { REQUESTED_VERSION: "1.0.1" }, { GITHUB_REPOSITORY: "other/repo" }])
    assert.throws(() => run("guard", bad));
  for (const tag of ["v1.0.0", "v1.0.1"]) {
    write("versions.json", JSON.stringify([tag]));
    assert.throws(() => run("guard"));
  }
  write("versions.json", '["v0.9.9"]');
  run("guard");
  const prefix = "YT-Media-Downloader-1.0.0-";
  const setup = prefix + "windows-x64-setup.exe";
  const names = [prefix + "candidate-windows-x64-setup.exe", prefix + "portable-windows-x64.zip"];
  write("artifacts/SHA256SUMS.txt", names.map(n => createHash("sha256").update(n).digest("hex") + "  " + n).join("\r\n"));
  for (const name of names) write("artifacts/" + name, name);
  run("stage");
  assert.equal(read(setup), names[0]);
  write("publish/" + setup + ".sig", "YWJj");
  run("manifest");
  const info = JSON.parse(read("latest.json"));
  assert.equal(info.version, "1.0.0");
  assert.equal(info.platforms["windows-x86_64"].url, "https://github.com/gabriell6225/YT-Media-Downloader/releases/download/v1.0.0/" + setup);
  assert.equal(read("SHA256SUMS.txt").trim().split("\n").length, 4);
  rmSync(join(root, "publish"), { recursive: true });
  write("artifacts/" + names[0], "modified");
  assert.throws(() => run("stage"));
} finally {
  rmSync(root, { recursive: true, force: true });
}
