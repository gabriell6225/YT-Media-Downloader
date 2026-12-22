// PERSIST-14: run the real UI functions, isolating the DOM and Tauri at the boundary.
// Use the existing compiler to select top-level functions without booting the WebView.
import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { runInNewContext } from "node:vm";
import ts from "typescript";

const source = ts.createSourceFile(
  "main.ts",
  readFileSync(new URL("../src/main.ts", import.meta.url), "utf8"),
  ts.ScriptTarget.Latest,
);
const functions = ["refresh", "sync", "control"].map((name) => {
  const fn = source.statements.find(
    (node) => ts.isFunctionDeclaration(node) && node.name?.text === name,
  );
  assert.ok(fn, `Missing frontend handler: ${name}`);
  return fn.getText(source);
});
const script = ts.transpile(functions.join("\n"), {
  target: ts.ScriptTarget.ES2022,
  module: ts.ModuleKind.None,
});

function setup({ fail, state = "paused", list } = {}) {
  const calls = [];
  const errors = [];
  const rendered = [];
  const timers = new Map();
  const callbacks = new Map();
  let timerId = 0;
  const ui = {
    queue: [{ id: 1, state: "active" }],
    pending: undefined,
    revision: 0,
    selected: undefined,
    info: { open: false },
    preferences: { notifications: false },
    window: {
      clearTimeout(id) {
        timers.delete(id);
        callbacks.delete(id);
      },
      setTimeout(callback, delay) {
        timers.set(++timerId, delay);
        callbacks.set(timerId, callback);
        return timerId;
      },
    },
    render: () => rendered.push(ui.queue[0]?.state),
    track: () => [],
    notify: (message) => errors.push(message),
    invoke: async (command) => {
      calls.push(command);
      if (command === "control_download") {
        if (fail) throw new Error("queue write failed");
        return;
      }
      assert.equal(command, "list_downloads");
      return list ? list() : [{ id: 1, state }];
    },
  };
  const { control, sync } = runInNewContext(script + "\n({ control, sync })", ui);
  async function tick(delay) {
    assert.deepEqual([...timers.values()], [delay]);
    const callback = callbacks.get(ui.pending);
    ui.window.clearTimeout(ui.pending);
    await callback();
  }
  return { calls, errors, rendered, timers, ui, control, sync, tick };
}

async function pause(fail) {
  const app = setup({ fail });
  await app.control("pause", 1);
  return app;
}

test("PERSIST-14: refresh after a successful pause (control case)", async () => {
  const { calls, errors, rendered } = await pause(false);
  assert.deepEqual(errors, []);
  assert.deepEqual(calls, ["control_download", "list_downloads"]);
  assert.deepEqual(rendered, ["paused"]);
});

test("PERSIST-14: reconcile the actual pause even if saving failed", async () => {
  const { calls, errors, rendered } = await pause(true);
  assert.equal(errors.length, 1);
  assert.deepEqual(calls, ["control_download", "list_downloads"]);
  assert.deepEqual(rendered, ["paused"]);
});

test("PERSIST-14: failed pause all updates details and stops active polling", async () => {
  const app = setup({ fail: true });
  app.ui.selected = app.ui.queue[0];
  app.ui.info.open = true;
  const details = [];
  app.ui.showDetails = (item) => details.push(item.state);
  app.ui.pending = app.ui.window.setTimeout(app.sync, 500);
  await app.control("pause", null);
  assert.deepEqual(app.errors, ["Error: queue write failed"]);
  assert.deepEqual(details, ["paused"]);
  assert.equal(app.ui.selected.state, "paused");
  assert.equal(app.timers.size, 0);
});

for (const [action, state] of [
  ["resume", "paused"],
  ["remove", "active"],
  ["prioritize", "active"],
  ["clear", "done"],
]) {
  test(`PERSIST-14: rejected ${action} renders backend state without repeating command`, async () => {
    const app = setup({ fail: true, state });
    await app.control(action, action === "clear" ? null : 1);
    assert.deepEqual(app.calls, ["control_download", "list_downloads"]);
    assert.deepEqual(app.errors, ["Error: queue write failed"]);
    assert.deepEqual(app.rendered, [state]);
    assert.deepEqual([...app.timers.values()], state === "active" ? [500] : []);
  });
}

test("PERSIST-14: failed refresh keeps the command error and last known queue", async () => {
  const app = setup({
    fail: true,
    list() {
      throw new Error("read failed");
    },
  });
  await app.control("pause", 1);
  assert.deepEqual(app.calls, ["control_download", "list_downloads"]);
  assert.deepEqual(app.errors, ["Error: queue write failed"]);
  assert.deepEqual(app.rendered, []);
  assert.equal(app.ui.queue[0].state, "active");
  assert.deepEqual([...app.timers.values()], [500]);
});

test("PERSIST-14: refresh errors after successful controls are still visible", async () => {
  const app = setup({
    list() {
      throw new Error("read failed");
    },
  });
  await app.control("pause", 1);
  assert.deepEqual(app.errors, ["Error: read failed"]);
});

test("PERSIST-14: an older poll cannot undo a reconciled pause", async () => {
  const old = Promise.withResolvers();
  let first = true;
  const app = setup({
    fail: true,
    list() {
      if (!first) return [{ id: 1, state: "paused" }];
      first = false;
      return old.promise;
    },
  });
  const polling = app.sync();
  await app.control("pause", 1);
  old.resolve([{ id: 1, state: "active" }]);
  await polling;
  assert.deepEqual(app.rendered, ["paused"]);
  assert.equal(app.timers.size, 0);
});

// PERSIST-22: a failed reconciliation must retry only reads, even when the
// previous snapshot contains nothing that would normally cause a poll.
test("PERSIST-22: resume the last paused item after a transient read failure", async () => {
  let reads = 0;
  const app = setup({
    list() {
      if (!reads++) throw new Error("offline");
      return [{ id: 1, state: "active" }];
    },
  });
  app.ui.queue[0].state = "paused";
  await app.control("resume", 1);
  assert.equal(app.ui.queue[0].state, "paused");
  await app.tick(500);
  assert.deepEqual(app.calls, ["control_download", "list_downloads", "list_downloads"]);
  assert.deepEqual(app.rendered, ["active"]);
  assert.deepEqual(app.errors, ["Error: offline"]);
  assert.deepEqual([...app.timers.values()], [500]);
});

test("PERSIST-22: back off without obscuring the control error, then stop on success", async () => {
  let offline = true;
  const app = setup({
    fail: true,
    list() {
      if (offline) throw new Error("read failed");
      return [{ id: 1, state: "paused" }];
    },
  });
  await app.control("pause", 1);
  for (const delay of [500, 1000, 2000, 4000, 8000, 8000]) await app.tick(delay);
  assert.deepEqual(app.errors, ["Error: queue write failed"]);
  offline = false;
  await app.tick(8000);
  assert.deepEqual(app.rendered, ["paused"]);
  assert.equal(app.timers.size, 0);
  assert.equal(app.calls.filter((c) => c === "control_download").length, 1);
});

test("PERSIST-22: a stale rejection cannot replace a newer timer or error", async () => {
  const old = Promise.withResolvers();
  let reads = 0;
  const app = setup({
    list() {
      if (!reads++) return old.promise;
      throw new Error("new failure");
    },
  });
  app.ui.queue = [];
  const first = app.sync();
  await app.sync();
  await app.tick(500);
  const pending = app.ui.pending;
  old.reject(new Error("stale failure"));
  await first;
  assert.deepEqual(app.errors, ["Error: new failure"]);
  assert.equal(app.ui.pending, pending);
  assert.deepEqual([...app.timers.values()], [1000]);
});

test("PERSIST-22: a fresh sync supersedes retries and resets backoff", async () => {
  let offline = true;
  const app = setup({
    list() {
      if (offline) throw new Error("offline");
      return [{ id: 1, state: "scheduled" }];
    },
  });
  await app.sync();
  await app.tick(500);
  offline = false;
  await app.sync();
  assert.deepEqual([...app.timers.values()], [1500]);
  offline = true;
  await app.tick(1500);
  assert.deepEqual([...app.timers.values()], [500]);
  assert.deepEqual(app.errors, ["Error: offline", "Error: offline"]);
});
