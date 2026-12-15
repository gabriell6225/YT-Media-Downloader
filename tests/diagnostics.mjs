import { test } from "node:test";
import assert from "node:assert/strict";
import { diagnostics } from "../src/diagnostics.ts";
const m = {
  title: "secret",
  channel: "secret",
  url: "secret",
  error: "secret",
  file: "secret",
  first_progress_ms: 1600,
  cache_hit: true,
  timing: {
    lookup_ms: 4000,
    cache_age_ms: 123,
    slot_ms: 4010,
    metadata_ms: 800,
    parallel: 4,
    bytes_per_second: 0,
    priority_progress_ms: 5610,
  },
};
test("performance separates lookup, handoff and media without exposing identifiers", () => {
  const s = diagnostics(m);
  assert.doesNotMatch(s, /secret/);
  assert.match(s, /Sem limite/);
  assert.match(s, /5610 ms/);
  assert.match(s, /Dos formatos ao primeiro progresso · 800 ms/);
  assert.match(
    diagnostics({ ...m, timing: { ...m.timing, bytes_per_second: 125000 } }),
    /1 Mbps/,
  );
});
test("private and legacy entries do not expose metrics", () => {
  assert.equal(diagnostics({ ...m, private: true }), "");
  assert.equal(diagnostics({}), "");
});
