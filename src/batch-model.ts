export type Entry = {
  id: string;
  title: string;
  channel: string;
  seconds: number | null;
  available: boolean;
};
export type Candidate = Entry & {
  playlist?: string;
  albumInfo?: { name: string; total: number; artist: string };
  position?: number;
  music: boolean;
  url: string;
};
export type Item = Candidate & {
  checked: boolean;
  format: string;
  quality: string;
};
type Defaults = {
  sound: boolean;
  audio: string;
  bitrate: string;
  video: string;
  quality: string;
};
export const resolutions = [
  "4K",
  "1440p",
  "1080p",
  "720p",
  "480p",
  "360p",
  "240p",
  "144p",
];
export const videos = ["MP4", "WEBM", "MKV"];

export function needsBatch(value: string) {
  const text = value.trim();
  if (/\s/.test(text)) return true;
  try {
    return new URL(text).pathname.replace(/\/+$/, "") === "/playlist";
  } catch {
    return false;
  }
}

export function expand(url: string, entries?: Entry[]): Candidate[] {
  const source = new URL(url);
  const music = source.hostname === "music.youtube.com";
  const id = source.searchParams.get("v") || "";
  const rows = entries ?? [
    { id, title: "", channel: "", seconds: null, available: !!id },
  ];
  return rows.map((row, i) => ({
    position: entries ? i + 1 : undefined,
    ...row,
    music,
    url: source.origin + "/watch?v=" + row.id,
  }));
}

export function prepare(rows: Candidate[], defaults: Defaults) {
  const seen = new Set<string>();
  const items: Item[] = [];
  let duplicates = 0;
  for (const row of rows) {
    if (row.available && seen.has(row.url)) {
      duplicates++;
      continue;
    }
    if (row.available) seen.add(row.url);
    const audio = row.music || defaults.sound;
    const format = audio ? defaults.audio : defaults.video;
    items.push({
      ...row,
      checked: row.available,
      format,
      quality: format.startsWith("Original")
        ? "Original"
        : audio
          ? defaults.bitrate
          : defaults.quality,
    });
  }
  return { items, duplicates };
}

export function applyGroup(items: Item[], format: string, quality: string) {
  let skipped = 0;
  for (const row of items) {
    if (!row.checked || !row.available) continue;
    if (row.music && videos.includes(format)) {
      skipped++;
      continue;
    }
    row.format = format;
    row.quality = quality;
  }
  return skipped;
}

export function requests(items: Item[], privateMode: boolean) {
  return items
    .filter((row) => row.checked && row.available)
    .map((row) => ({
      request: {
        url: row.url,
        format: row.format,
        quality: row.quality,
        private: privateMode,
      },
      album: row.albumInfo,
      position: row.position ?? items.indexOf(row) + 1,
      title: row.title || row.id,
      playlist: row.playlist ?? "",
    }));
}

// Keep the two next selections at the front. Interaction signals only change
// which metadata to request. requests() still preserves the playlist order.
export type Interest = "edited" | "marked";
export function reviewPlan(
  items: Item[],
  signals: Map<Item, Interest>,
  privateMode: boolean,
) {
  if (privateMode) return [];
  const selected = items.filter((row) => row.available && row.checked);
  const recent = [...signals.keys()]
    .reverse()
    .filter((row) => row.checked && row.available);
  const ordered = new Set([
    ...selected.slice(0, 2),
    ...recent.filter((row) => signals.get(row) === "edited"),
    ...recent,
    ...selected.slice(2, 6),
  ]);
  return [...ordered]
    .slice(0, 6)
    .map((item) => ({ url: item.url, interest: signals.get(item) ?? null }));
}
