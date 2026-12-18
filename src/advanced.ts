import { audio, choices, preferences, rates } from "./preferences";
import { size, decimal } from "./queue";

export interface Track {
  id: string;
  ext: string;
  video: string;
  audio: string;
  language: string;
  range: string;
  height: number | null;
  width: number | null;
  fps: number | null;
  bitrate: number | null;
  bytes: number | null;
  estimated: boolean;
  containers: string[];
}
const get = <T extends HTMLElement = HTMLElement>(id: string) =>
  document.getElementById(id)! as T;
const output = get<HTMLSelectElement>("output"),
  sound = get<HTMLSelectElement>("soundTrack"),
  rate = get<HTMLSelectElement>("rate");
const tabs = [
  ...document.querySelectorAll<HTMLButtonElement>("#trackTabs button"),
];
const rows = get<HTMLTableSectionElement>("rows");
const kb = (t: Track) => (t.bitrate ? decimal(t.bitrate) + " kbps" : "—");
const bytes = (t: Track) =>
  t.bytes ? (t.estimated ? "≈ " : "") + size(t.bytes / 1e6) : "—";
const codec = (name: string) =>
  name
    .split(".")[0]
    .replace(/^avc1$/, "H.264")
    .replace(/^av01$/, "AV1")
    .replace(/^mp4a$/, "AAC")
    .replace(/^vp09$/, "VP9");
export const height = (q: string) => (q === "4K" ? 2160 : parseInt(q));
export function setupTracks(
  tracks: Track[],
  music: boolean,
  update: (audioOnly: boolean) => void,
) {
  const sounds = tracks.filter((t) => !t.video && t.audio).reverse();
  const videos = music
    ? []
    : tracks
        .filter((t) => t.video)
        .reverse()
        .sort((a, b) => b.height! - a.height!);
  const groups = [
    videos.filter((t) => t.audio || sounds.length),
    videos.filter((t) => !t.audio),
    sounds,
  ];
  const first =
    (preferences.sound || music) && sounds.length
      ? 2
      : groups.findIndex((group) => group.length);
  if (first < 0) return;
  let video: Track | undefined;
  let mode = first;
  const audioTrack = () =>
    mode === 1 || video?.audio
      ? undefined
      : sounds.find((t) => t.id === sound.value);
  function result() {
    const a = audioTrack();
    return {
      selection: { video: video?.id ?? null, audio: a?.id ?? null },
      format: output.value,
      quality: video
        ? video.height + "p"
        : output.value.startsWith("Original")
          ? "Original"
          : rate.value,
    };
  }
  function summary() {
    const a = audioTrack();
    const selected = [video, a].filter((x): x is Track => !!x);
    const total = selected.some((t) => !t.bytes)
      ? "Tamanho desconhecido"
      : "Download " +
        (selected.some((t) => t.estimated) ? "≈ " : "") +
        size(selected.reduce((n, t) => n + t.bytes!, 0) / 1e6);
    const detail =
      mode === 2
        ? output.value.startsWith("Original")
          ? output.value === "Original otimizado"
            ? "Cópia sem recodificação · WebM Opus → .opus · Dados opcionais"
            : "Sem conversão"
          : "Taxa alvo de " + rate.value
        : mode === 1
          ? "Sem áudio"
          : video?.audio
            ? "Áudio incluído"
            : "Vídeo e áudio sem recodificação";
    get("summary").textContent = [
      total,
      detail,
      mode !== 2 &&
      output.value !== preferences.video &&
      !video?.containers
        .filter((c) => !a || a.containers.includes(c))
        .includes(preferences.video)
        ? "Contêiner ajustado por compatibilidade"
        : "",
    ]
      .filter(Boolean)
      .join(" · ");
    get("convert").hidden = mode !== 2 || output.value.startsWith("Original");
  }
  function containers() {
    const a = audioTrack();
    get("trackSound").hidden = mode === 1 || !!video?.audio;
    get("outLabel").textContent = mode === 2 ? "Formato de saída" : "Contêiner";
    if (video)
      choices(
        output,
        video.containers.filter((c) => !a || a.containers.includes(c)),
        preferences.video,
      );
    else choices(output, audio, preferences.audio);
    summary();
  }
  function select(index: number) {
    mode = index;
    tabs.forEach((tab, i) => {
      tab.hidden = !groups[i].length;
      tab.setAttribute("aria-pressed", String(i === mode));
    });
    get("trackTabs").hidden = music;
    get("trackList").hidden = mode === 2;
    const list = groups[mode];
    video =
      mode === 2
        ? undefined
        : list.find(
            (t) =>
              t.height! <= height(preferences.quality) &&
              t.containers.includes(preferences.video),
          ) ||
          list.find((t) => t.height! <= height(preferences.quality)) ||
          list[list.length - 1];
    rows.replaceChildren();
    if (video)
      for (const t of list) {
        const row = rows.insertRow();
        const radio = document.createElement("input");
        radio.type = "radio";
        radio.name = "track";
        radio.checked = t === video;
        radio.setAttribute(
          "aria-label",
          "Faixa " + t.id + " " + t.height + "p " + t.video,
        );
        row.insertCell().append(radio, t.height + "p");
        const full = [t.video, t.audio].filter(Boolean).join(" + ");
        for (const value of [
          t.fps ? decimal(t.fps) : "—",
          codec(t.video) + (t.audio ? " + " + codec(t.audio) : ""),
          t.range || "—",
          kb(t),
          bytes(t),
          t.id,
        ])
          row.insertCell().textContent = value;
        row.title = [
          t.width ? t.width + " × " + t.height : "",
          full,
          t.ext,
          t.language,
        ]
          .filter(Boolean)
          .join(" · ");
        row.onclick = (e) => {
          if (e.target !== radio) radio.click();
        };
        radio.onchange = () => {
          video = t;
          containers();
        };
      }
    const ordered = [...sounds].sort(
      (a, b) =>
        Number(b.containers.includes(preferences.video)) -
        Number(a.containers.includes(preferences.video)),
    );
    sound.replaceChildren(
      ...(mode === 2 ? sounds : ordered).map(
        (t) =>
          new Option(
            [t.language, codec(t.audio), t.ext, kb(t), bytes(t), "#" + t.id]
              .filter(Boolean)
              .join(" · "),
            t.id,
          ),
      ),
    );
    containers();
    update(mode === 2);
    const selected = rows.querySelector("input:checked")?.closest("tr");
    if (selected)
      get("trackList").scrollTop =
        selected.offsetTop - get("trackList").clientHeight / 2 - 16;
  }
  choices(rate, rates, preferences.bitrate);
  rate.onchange = output.onchange = summary;
  sound.onchange = () => (mode === 2 ? summary() : containers());
  tabs.forEach((tab, i) => (tab.onclick = () => select(i)));
  select(first);
  return result;
}
