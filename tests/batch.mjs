import { test } from "node:test";
import assert from "node:assert/strict";
import {
  needsBatch,
  expand,
  prepare,
  applyGroup,
  requests,
  reviewPlan,
} from "../src/batch-model.ts";

const defaults = {
  sound: false,
  video: "MP4",
  quality: "1080p",
  audio: "MP3",
  bitrate: "192 kbps",
};
const playlist =
  "https://youtube.com/playlist?list=PLDi3BgFShKRyoEW2eyKAtV790PSGNVlzM&si=Ssfm9VhImz1teaan";
const video = "https://www.youtube.com/watch?v=abcdefghijk";
const music = "https://music.youtube.com/watch?v=1234567890A";

test("playlist links and multi-line clipboard enter review", () => {
  assert.ok(needsBatch(playlist));
  assert.ok(needsBatch(video + "\r\n" + music));
  assert.ok(needsBatch(video + " " + music));
  assert.ok(!needsBatch(video + "&list=PLabc"));
  assert.ok(!needsBatch(video + "\n"));
});

test("selection persists, overrides apply only to checked playable items", () => {
  const candidates = expand("https://www.youtube.com/playlist?list=PLabc", [
    { id: "abcdefghijk", title: "Primeiro", available: true },
    { id: "", title: "Privado", available: false },
    { id: "1234567890A", title: "Segundo", available: true },
    { id: "1234567890B", title: "Terceiro", available: true },
  ]);
  const { items, duplicates } = prepare(
    [...candidates, ...expand(video)],
    defaults,
  );
  assert.equal(duplicates, 1);
  items[3].checked = false;
  applyGroup(items, "MP4", "720p");
  items[2].quality = "480p";
  assert.equal(items[3].quality, "1080p");
  const result = requests(items, true);
  assert.deepEqual(
    result.map((x) => x.request.quality),
    ["720p", "480p"],
  );
  assert.equal(result[0].request.url, video);
  assert.equal(result[1].request.private, true);
  assert.ok(result.every((x) => !x.request.url.includes("list=")));
});

test("mixed links preserve audio-only rules and Original", () => {
  const { items } = prepare([...expand(video), ...expand(music)], defaults);
  assert.equal(applyGroup(items, "WEBM", "4K"), 1);
  assert.equal(items[1].format, "MP3");
  assert.equal(items[1].quality, "192 kbps");
  applyGroup(items, "Original", "Original");
  assert.ok(
    requests(items, false).every((x) => x.request.quality === "Original"),
  );
  items.forEach((row) => {
    row.checked = false;
  });
  assert.deepEqual(requests(items, false), []);
});

test("bounded review protects album order and excludes private, unchecked and unavailable items", () => {
  const candidates = expand(
    playlist,
    Array.from({ length: 50 }, (_, i) => ({
      id: String(i).padStart(11, "0"),
      title: "Faixa " + i,
      available: i !== 3,
    })),
  );
  const { items } = prepare(candidates, defaults);
  const hints = new Map([
    [items[19], "marked"],
    [items[38], "edited"],
    [items[40], "edited"],
    [items[3], "marked"],
  ]);
  items[40].checked = false;
  const before = requests(items, false);
  const suggested = reviewPlan(items, hints, false);
  assert.deepEqual(
    suggested.map((c) => c.url),
    [0, 1, 38, 19, 2, 4].map((i) => items[i].url),
  );
  assert.deepEqual(reviewPlan(items, hints, true), []);
  assert.deepEqual(requests(items, false), before);
});
