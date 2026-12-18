import { alertTracker } from "../src/alerts.ts";
import { test } from "node:test";
import assert from "node:assert/strict";
import { copiedLink, selection, totals } from "../src/features.ts";
import { expand, prepare, requests } from "../src/batch-model.ts";
test("Only isolated public YouTube URLs produce canonical clipboard suggestions", () => {
  const expected = "https://www.youtube.com/watch?v=abcdefghijk";
  for (const raw of [
    "https://youtu.be/abcdefghijk?si=abc",
    "https://youtube.com/shorts/abcdefghijk",
    expected + "&list=PLabc",
  ])
    assert.equal(copiedLink(raw), expected);
  for (const raw of [
    "private text",
    expected + " hello",
    "https://youtube.com.example/watch?v=abcdefghijk",
    "https://user@youtu.be/abcdefghijk",
    "javascript:alert(1)",
    "https://youtu.be/x",
  ])
    assert.equal(copiedLink(raw), "");
  assert.equal(
    copiedLink("https://music.youtube.com/playlist?list=PLabc&si=abc"),
    "https://music.youtube.com/playlist?list=PLabc",
  );
});
test("Caption selection is opt-in, bounded and literal", () => {
  assert.equal(selection("srt", "", ""), undefined);
  assert.deepEqual(selection("vtt", "pt-BR, en", "es"), {
    format: "vtt",
    manual: ["pt-BR", "en"],
    automatic: ["es"],
  });
  for (const s of ["en.*", "all", "--exec", "pt", "a b c d e f g h"])
    assert.throws(() => selection("srt", s, "pt"));
});
test("Statistics use local calendar boundaries and completed media only", () => {
  const now = new Date(2026, 5, 12, 10);
  const items = [
    { done: true, bytes: 100, at: +new Date(2026, 5, 6) },
    { done: false, bytes: 200, at: +now },
    { done: true, bytes: 300, at: +new Date(2026, 5, 5, 23, 59) },
  ];
  assert.deepEqual(totals(items, 7, now), {
    items: 2,
    done: 1,
    errors: 1,
    bytes: 100,
  });
  assert.equal(totals(items, 1, now).bytes, 0);
  assert.equal(totals(items, 0, now).bytes, 400);
});
test("Playlist position survives filtering", () => {
  const { items } = prepare(
    expand("https://youtube.com/playlist?list=example", [
      { id: "aaaaaaaaaaa", available: false },
      { id: "bbbbbbbbbbb", available: true },
    ]),
    { video: "MP4", quality: "720p" },
  );
  assert.equal(requests(items, false)[0].position, 2);
});

import { emptyClipboard } from "../src/features.ts";
test("Empty clipboard starts monitoring, a busy one keeps the privacy baseline pending", () => {
  assert.equal(
    emptyClipboard(
      "The clipboard contents were not available in the requested format or the clipboard is empty.",
    ),
    true,
  );
  assert.equal(
    emptyClipboard(
      "The native clipboard is not accessible due to being held by another party.",
    ),
    false,
  );
});
import { failure } from "../src/errors.ts";
test("Public summaries classify confirmed errors without technical data", () => {
  for (const [reason, expected] of [
    ["This video is unavailable", "Vídeo indisponível"],
    ["Private video. Sign in", "Vídeo privado"],
    ["Sign in to confirm", "Autenticação necessária"],
    ["Requested format is not available", "Formato indisponível"],
    ["Connection reset", "Falha de conexão"],
    ["HTTP 403", "Não foi possível concluir o download."],
  ]) {
    const [title, tip] = failure("ERROR: [youtube] 00000000000: " + reason);
    assert.equal(title, expected);
    assert.ok(!tip.includes("000000"));
  }
});
test("Original otimizado uses the source quality", () => {
  const { items } = prepare(
    expand("https://music.youtube.com/watch?v=abcdefghijk"),
    { audio: "Original otimizado", bitrate: "192 kbps" },
  );
  assert.equal(requests(items, false)[0].request.quality, "Original");
});

import { localTime, parseTime } from "../src/schedule.ts";
test("local schedule rejects expired and normalized invalid dates", () => {
  const now = new Date(2030, 0, 1, 10).getTime();
  assert.equal(parseTime(localTime(now + 120000), now), now + 120000);
  for (const value of ["", "2030-02-30T11:00", localTime(now)])
    assert.throws(() => parseTime(value, now));
});
test("a scheduled track keeps a batch open", () => {
  const track = alertTracker();
  const row = { id: 1, batch_id: 1, state: "active" };
  const next = { id: 2, batch_id: 1, state: "scheduled" };
  track([row, next]);
  row.state = "done";
  assert.deepEqual(track([row, next]), []);
  next.state = "done";
  assert.match(track([row, next])[0], /2 concluído/);
});

import { clock, seconds, interval } from "../src/clip.ts";
test("clip validates time fields and duration", () => {
  assert.equal(clock(3723), "01:02:03");
  assert.equal(seconds("2:07"), 127);
  assert.deepEqual(interval("00:05", "01:00", 60, true), {
    start: 5,
    end: 60,
    precise: true,
  });
  for (const input of [
    "",
    "-1",
    "00:00",
    "00:60",
    "1:61:12",
    "00:01:01",
    "00:01:02.0",
  ])
    assert.throws(() => interval("00:00", input, 60, false));
  assert.throws(() => interval("00:12", "00:10", 60, false));
});
