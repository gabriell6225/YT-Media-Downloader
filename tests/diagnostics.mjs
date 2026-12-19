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

test("prediction and transport metrics distinguish site wait from network timing", () => {
  const timing = {
    ...m.timing,
    lookup: { origin: "review", parse_ms: 4, response_ms: 4410 },
    before_priority: true,
    site_wait_ms: 4000,
    internal_retries: 1,
    transport: {
      host: "secret",
      dns_ms: 12,
      tcp_ms: 32,
      connect_after_ms: 4100,
      encrypted_after_ms: 4200,
      throttled_ms: 75,
      connections: 1,
      attempts: 2,
    },
  };
  const report = diagnostics({ ...m, timing });
  assert.match(report, /Seleção do lote/);
  assert.match(report, /pronta antes da prioridade/);
  assert.match(report, /Espera informada pela fonte · 4000 ms/);
  assert.match(report, /Resolução DNS · 12 ms/);
  assert.match(report, /Tentativas TCP · 2/);
  assert.match(report, /resposta criptografada · 4200 ms/);
  assert.doesNotMatch(report, /secret/);
  assert.equal(diagnostics({ ...m, private: true, timing }), "");
});

import { alertTracker } from "../src/alerts.ts";
test("um aviso por lote, sem repetir o histórico ou expor incógnitos", () => {
  const track = alertTracker();
  const row = (id, state, priv = false) => ({
    id,
    batch_id: 7,
    state,
    private: priv,
    title: "oculto",
  });
  assert.deepEqual(track([row(1, "done")]), []);
  assert.deepEqual(track([row(2, "done", true)]), []);
  assert.deepEqual(track([row(3, "active"), row(4, "error")]), []);
  const end = [row(3, "done"), row(4, "error"), row(5, "done", true)];
  assert.deepEqual(track(end), [
    "Lote finalizado · 1 concluído(s) · 1 falha(s)",
  ]);
  assert.deepEqual(track(end), []);
  assert.deepEqual(track([{ ...row(6, "done"), batch_id: 8 }]), [
    "Download concluído.",
  ]);
});

test("copied diagnostics use the running package version, including future builds", () => {
  for (const version of ["1.0.0", "7.4.2-rc.1"]) {
    assert.ok(diagnostics(m, version).startsWith("YT-Media-Downloader v" + version + " ·"));
    assert.equal(diagnostics({ ...m, private: true }, version), "");
  }
  assert.match(diagnostics(m), /versão indisponível/);
});
