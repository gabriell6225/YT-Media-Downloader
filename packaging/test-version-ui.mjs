// Exercise the packaged WebView and native clipboard, not a dev-server build.
// A synthetic completed entry exercises Details without media traffic in CI.
import assert from "node:assert/strict";
import fs from "node:fs";
import net from "node:net";
import os from "node:os";
import path from "node:path";
import { spawn, spawnSync } from "node:child_process";
import { randomInt } from "node:crypto";
import { setTimeout as sleep } from "node:timers/promises";

const [binary, expected, mode] = process.argv.slice(2);
const hosted = process.env.GITHUB_ACTIONS === "true" &&
  process.env.RUNNER_ENVIRONMENT === "github-hosted";
assert.equal(process.platform, "win32");
assert.ok(["installed", "portable"].includes(mode));
assert.match(expected, /^\d+\.\d+\.\d+(-[0-9A-Za-z.-]+)?$/);
assert.ok(hosted || mode === "portable", "only hosted CI may seed an installed profile");
const scratch = fs.realpathSync(hosted ? process.env.RUNNER_TEMP : os.tmpdir());
const exe = fs.realpathSync(binary);
function inside(root, candidate) {
  const relative = path.relative(root, candidate);
  return !!relative && relative !== ".." && !relative.startsWith(".." + path.sep) &&
    !path.isAbsolute(relative);
}
assert.ok(inside(scratch, exe), "test binary must be in the runner's temporary area");
assert.equal(path.basename(exe), "yt-media-downloader.exe");
const home = path.dirname(exe);
assert.equal(fs.existsSync(path.join(home, "portable.flag")), mode === "portable");
const profile = mode === "portable" ? path.join(home, "Data") :
  path.join(process.env.LOCALAPPDATA, "com.ytmedia.downloader");
assert.ok(hosted || !fs.existsSync(profile), "local portable test needs a fresh copy with no Data");
const queue = path.join(profile, "queue.json");
const before = fs.existsSync(queue) ? fs.readFileSync(queue) : null;
const previousQueue = before && JSON.parse(before);
assert.ok(!before || (Array.isArray(previousQueue) && previousQueue.length === 0),
  "do not change a populated queue");
const folder = fs.mkdtempSync(path.join(scratch, "ytm-ver-"));
assert.ok(inside(scratch, fs.realpathSync(folder)));
const webview = path.join(folder, "WebView");
const id = 703125;
const media = { id, url: "https://www.youtube.com/watch?v=abcdefghijk", format: "MP4",
  quality: "144p", private: false, state: "done", title: "QA version fixture", channel: "QA",
  phase: "Concluído", percent: 100, mb: 0, received: 0, speed: 0, file: null, completed: 1,
  destination: folder, files: [], timing: { parallel: 1, dispatch_ms: randomInt(10000, 2000000000) } };

let child, launchError, ws, seeded = false;
const stopped = () => !child?.pid || child.exitCode !== null || child.signalCode !== null;
async function waitFor(fn, label, ms = 30000) {
  const end = Date.now() + ms;
  let last;
  while (Date.now() < end) {
    const value = await fn().catch(error => { last = error; });
    if (value) return value;
    await sleep(200);
  }
  throw Error(label + (last ? ": " + last.message : ""));
}

function packagedPage(target) {
  if (target.type !== "page") return false;
  try {
    const url = new URL(target.url);
    return ["http:", "https:"].includes(url.protocol) && url.hostname === "tauri.localhost";
  } catch {
    return false;
  }
}

async function debugPort() {
  const server = net.createServer();
  await new Promise((resolve, reject) => {
    server.once("error", reject).listen(0, "127.0.0.1", resolve);
  });
  const port = server.address().port;
  await new Promise((resolve, reject) => server.close(error => error ? reject(error) : resolve()));
  return port;
}

try {
  fs.mkdirSync(profile, { recursive: true });
  seeded = true;
  fs.writeFileSync(queue, JSON.stringify([{ work: path.join(folder, ".yt-media-1-" + id), media }]));
  const port = await debugPort();
  // The shortcut check already started WebView2 with its normal arguments.
  // Its browser process can outlive the app. Give the test launch a separate
  // browser profile so it cannot be reattached to that process.
  child = spawn(exe, [], { cwd: home, stdio: "ignore", env: { ...process.env,
    WEBVIEW2_USER_DATA_FOLDER: webview,
    WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS:
      "--remote-debugging-address=127.0.0.1 --remote-debugging-port=" + port } });
  child.once("error", error => { launchError = error.code ?? error.name; });
  const loopback = "127.0.0.1:" + port;
  let target;
  try {
    target = await waitFor(async () => {
      if (launchError || stopped()) return { stopped: true };
      const response = await fetch("http://" + loopback + "/json/list",
        { signal: AbortSignal.timeout(1500) }).catch(error => {
          throw Error("loopback debugger not reachable (" + (error.cause?.code ?? error.name) + ")");
        });
      if (!response.ok) throw Error("loopback debugger HTTP " + response.status);
      const targets = await response.json();
      const app = targets.find(packagedPage);
      if (!app) throw Error("debugger reachable, but no packaged Tauri page");
      return app;
    }, mode + ": no packaged app view (isolated WebView profile)", 55000);
  } catch (error) {
    throw Error(error.message + "; profile created=" + fs.existsSync(webview));
  }
  assert.ok(!target.stopped, mode + ": app exited before debugging could start (" +
    (launchError ?? child.exitCode ?? child.signalCode) + ")");
  const endpoint = new URL(target.webSocketDebuggerUrl);
  assert.equal(endpoint.protocol, "ws:");
  assert.equal(endpoint.host, loopback);
  assert.ok(endpoint.pathname.startsWith("/devtools/page/"));

  ws = new WebSocket(endpoint);
  await new Promise((resolve, reject) => {
    const timer = setTimeout(() => reject(Error("WebView debugger handshake timed out")), 6000);
    ws.addEventListener("open", () => { clearTimeout(timer); resolve(); }, { once: true });
    ws.addEventListener("error", () => {
      clearTimeout(timer);
      reject(Error("WebView debugger handshake failed"));
    }, { once: true });
  });
  let seq = 0;
  const waiting = new Map();
  ws.addEventListener("message", ({ data }) => {
    const value = JSON.parse(data);
    const request = waiting.get(value.id);
    if (!request) return;
    waiting.delete(value.id);
    clearTimeout(request.timer);
    if (value.error) request.reject(Error(value.error.message));
    else request.resolve(value.result);
  });
  ws.addEventListener("close", () => {
    for (const request of waiting.values()) {
      clearTimeout(request.timer);
      request.reject(Error("WebView debugger closed"));
    }
    waiting.clear();
  });
  async function evaluate(expression) {
    const id = ++seq;
    const answer = await new Promise((resolve, reject) => {
      const timer = setTimeout(() => {
        waiting.delete(id);
        reject(Error("WebView evaluation timed out"));
      }, 6000);
      waiting.set(id, { resolve, reject, timer });
      ws.send(JSON.stringify({ id, method: "Runtime.evaluate", params: {
        expression, returnByValue: true, userGesture: true, awaitPromise: true
      } }));
    });
    assert.ok(!answer.exceptionDetails, "WebView evaluation failed");
    return answer.result.value;
  }
  const js = JSON.stringify;
  const element = selector => "document.querySelector(" + js(selector) + ")";
  const readText = selector => evaluate(element(selector) + ".textContent");
  const visible = selector => evaluate("!!" + element(selector) + "?.checkVisibility()");
  async function assertVisible(selector) {
    assert.ok(await visible(selector), "expected visible " + selector);
  }
  async function click(selector) {
    const query = element(selector);
    await waitFor(() => evaluate("!!" + query + "?.checkVisibility() && !" + query + ".disabled"),
      "control did not become available: " + selector, 8000);
    await evaluate(query + ".click()");
  }
  await waitFor(async () => await readText("#aboutVersion") === "Versão " + expected,
    "About version did not resolve");
  await click("#settings");
  await click("#updatesTab");
  await assertVisible("#appVersion");
  assert.ok((await readText("#appVersion")).startsWith("Versão " + expected + " ·"),
    "Updates version does not match the package");
  await click(".prefBody aside button:last-child");
  await assertVisible("#aboutVersion");
  assert.equal(await readText("#aboutVersion"), "Versão " + expected);
  await click("#dismiss");
  await click("#list article.done button.more");
  await click("#details");
  await assertVisible("#measurements");
  const report = await readText("#measurements");
  assert.ok(report.startsWith("YT-Media-Downloader v" + expected + " ·"));
  assert.ok(!report.includes(media.title));
  await click("#copyTiming");
  await waitFor(async () => (await readText("#copyTiming")).includes("copiado"), "copy failed", 5000);
  await waitFor(async () => {
    const check = spawnSync("powershell.exe", ["-NoProfile", "-NonInteractive", "-STA", "-Command",
      "if(((Get-Clipboard -Raw) -replace '\\r') -ceq $env:YTMD_QA_REPORT){exit 0}else{exit 1}"],
      { env: { ...process.env, YTMD_QA_REPORT: report }, windowsHide: true, timeout: 4000 });
    if (check.error) throw Error("clipboard helper " + check.error.code);
    return check.status === 0;
  }, "actual clipboard differs from displayed diagnostics", 8000);
  await click("#info button");
  await click("#close").catch(() => {});
  await waitFor(async () => stopped(), "packaged app did not exit", 12000);
  console.log(mode + ": About, Updates, Details and actual clipboard match " +
    expected + " (synthetic public history).");
} finally {
  ws?.close();
  try {
    if (!stopped()) {
      child.kill();
      await waitFor(async () => stopped(), "test app did not stop", 12000);
    }
    if (seeded) {
      if (before) fs.writeFileSync(queue, before);
      else fs.rmSync(queue, { force: true });
    }
  } finally {
    // This is only the checked, dedicated temporary directory created above.
    fs.rmSync(folder, { recursive: true, force: true, maxRetries: 10, retryDelay: 250 });
  }
}
