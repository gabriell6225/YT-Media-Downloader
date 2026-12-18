import { invoke, isTauri } from "@tauri-apps/api/core";

import { allowAlerts } from "./notifications";
export const audio = [
  "MP3",
  "Opus",
  "AAC",
  "OGG Vorbis",
  "Original",
  "Original otimizado",
];
export const rates = ["320 kbps", "256 kbps", "192 kbps", "128 kbps"];
export function choices(
  el: HTMLSelectElement,
  values: string[],
  preferred: string,
) {
  el.replaceChildren(
    ...values.map(
      (x) =>
        new Option(
          x === "WEBM"
            ? "WebM"
            : x === "Original"
              ? "Original (sem conversão)"
              : x,
          x,
        ),
    ),
  );
  if (values.includes(preferred)) el.value = preferred;
}
interface Settings {
  pattern: string;
  theme: string;
  accent: string;
  watchClipboard: boolean;
  autoUpdates: boolean;
  version: number;
  advanced: boolean;
  sound: boolean;
  video: string;
  audio: string;
  quality: string;
  bitrate: string;
  bandwidth: number;
  parallel: number;
  metadata: boolean;
  notifications: boolean;
  organization: string;
  folder: string;
  audioFolder: string | null;
}
let factory: Settings = {
  pattern: "",
  theme: "",
  accent: "",
  watchClipboard: false,
  autoUpdates: true,
  version: 2,
  advanced: false,
  sound: false,
  video: "MP4",
  audio: "MP3",
  quality: "1080p",
  bitrate: "192 kbps",
  bandwidth: 0,
  parallel: 2,
  metadata: false,
  notifications: false,
  organization: "flat",
  folder: "Downloads",
  audioFolder: null,
};
export let preferences = { ...factory };
const id = <T extends HTMLElement = HTMLButtonElement>(key: string) =>
  document.getElementById(key)! as T;
const prefs = id<HTMLDialogElement>("prefs"),
  discard = id<HTMLDialogElement>("discard");
const panels = [...prefs.querySelectorAll("section")],
  menus = [...prefs.querySelectorAll<HTMLButtonElement>("aside button")];
const simple = id("prefSimple"),
  advanced = id("prefAdvanced"),
  kind = id<HTMLSelectElement>("prefType"),
  video = id<HTMLSelectElement>("prefVideo"),
  quality = id<HTMLSelectElement>("prefQuality"),
  sound = id<HTMLSelectElement>("prefAudio"),
  rate = id<HTMLSelectElement>("prefRate"),
  limit = id<HTMLInputElement>("prefLimit"),
  parallel = id<HTMLSelectElement>("parallel"),
  notifications = id<HTMLInputElement>("notifications"),
  organization = id<HTMLSelectElement>("organization"),
  metadata = id<HTMLInputElement>("metadata"),
  separate = id<HTMLInputElement>("separate"),
  folder = id("prefFolder"),
  music = id("audioFolder"),
  error = id("prefError");
function page(index: number) {
  panels.forEach((el, i) => {
    el.hidden = i !== index;
    menus[i].setAttribute("aria-pressed", String(i === index));
  });
  if (menus[index].id === "statsTab") void statistics();
  prefs.querySelector(".pages")!.scrollTop = 0;
}
menus.forEach((el, i) => (el.onclick = () => page(i)));
function mode(on: boolean) {
  advanced.setAttribute("aria-pressed", String(on));
  simple.setAttribute("aria-pressed", String(!on));
}
advanced.onclick = () => mode(true);
simple.onclick = () => mode(false);
function setPath(el: HTMLButtonElement, path: string) {
  el.querySelector("span")!.textContent = el.title = path;
}
for (const el of [folder, music])
  el.onclick = async () => {
    try {
      const path = await invoke<string | null>("choose_folder");
      if (path) setPath(el, path);
    } catch {
      showError("Não foi possível escolher a pasta.");
    }
  };
function showError(message = "") {
  error.textContent = message;
  error.hidden = !message;
}
separate.onchange = () => {
  music.hidden = !separate.checked;
};
sound.onchange = () => {
  rate.disabled = sound.value.startsWith("Original");
};
function shares() {
  const count = Number(parallel.value),
    total = Number(limit.value);
  const speed = (s: number) =>
    s.toLocaleString("pt-BR", { maximumSignificantDigits: 4 }) + " Mbps";
  id("split").replaceChildren(
    ...Array.from({ length: count }, () => document.createElement("span")),
  );
  id("split").hidden = !total;
  id("shareExample").textContent = total
    ? count === 1
      ? "Um download pode usar " + speed(total) + "."
      : "Com " +
        count +
        " downloads ativos, cada um recebe cerca de " +
        speed(total / count) +
        "."
    : "Sem limite de velocidade configurado.";
  id("priorityExample").textContent =
    total && count > 1
      ? "Com " +
        count +
        " ativos, a prioridade recebe cerca de " +
        speed((2 * total) / (count + 1)) +
        " e cada outro recebe " +
        speed(total / (count + 1)) +
        "."
      : "";
}
limit.oninput = parallel.onchange = shares;
function populate(p: Settings) {
  mode(p.advanced);
  theme.value = p.theme ?? "";
  accent.value = p.accent ?? "";
  applyLook(theme.value, accent.value);
  pattern.value = p.pattern ?? "";
  example();
  clipboard.checked = !!p.watchClipboard;
  id<HTMLInputElement>("autoUpdates").checked = p.autoUpdates;
  kind.selectedIndex = Number(p.sound);
  video.value = p.video;
  quality.value = p.quality;
  choices(sound, audio, p.audio);
  choices(rate, rates, p.bitrate);
  rate.disabled = p.audio.startsWith("Original");
  limit.value = p.bandwidth ? String(p.bandwidth / 125000) : "";
  parallel.value = String(p.parallel);
  metadata.checked = p.metadata;
  notifications.checked = !!p.notifications;
  organization.value = p.organization ?? "flat";
  shares();
  separate.checked = !!p.audioFolder;
  music.hidden = !separate.checked;
  setPath(folder, p.folder);
  setPath(music, p.audioFolder || p.folder);
  showError();
}
function draft(): Settings {
  return {
    version: 2,
    theme: theme.value,
    accent: accent.value,
    pattern: pattern.value.trim(),
    watchClipboard: clipboard.checked,
    autoUpdates: id<HTMLInputElement>("autoUpdates").checked,
    advanced: advanced.getAttribute("aria-pressed") === "true",
    sound: kind.selectedIndex === 1,
    video: video.value,
    audio: sound.value,
    quality: quality.value,
    bitrate: rate.value,
    bandwidth: Math.round(Number(limit.value) * 125000),
    parallel: Number(parallel.value),
    metadata: metadata.checked,
    notifications: notifications.checked,
    organization: organization.value,
    folder: folder.title,
    audioFolder: separate.checked ? music.title : null,
  };
}
let initial = "";
function cancel() {
  if (JSON.stringify(draft()) !== initial || !limit.validity.valid)
    discard.showModal();
  else prefs.close();
}
prefs.oncancel = (e) => {
  e.preventDefault();
  cancel();
};
prefs.onclose = () => {
  applyLook(preferences.theme, preferences.accent);
  if (isTauri()) void invoke("clear_picked");
};
id("dismiss").onclick = id("abort").onclick = cancel;
id("stay").onclick = () => discard.close();
id("leave").onclick = () => {
  discard.close();
  prefs.close();
};
id("defaults").onclick = () => populate(factory);

export function initPreferences(notify: (message: string) => void) {
  const ready = (async () => {
    if (!isTauri()) return;
    let legacy = null;
    try {
      legacy = JSON.parse(localStorage.getItem("preferences") || "null");
    } catch {}
    [preferences, factory] = await invoke<[Settings, Settings]>(
      "load_settings",
      { legacy },
    );
    applyLook(preferences.theme, preferences.accent);
  })().catch((e) => notify("Falha ao carregar as preferências. " + String(e)));
  id("settings").onclick = async () => {
    await ready;
    populate(preferences);
    initial = JSON.stringify(draft());
    page(0);
    prefs.showModal();
  };
  id("save").onclick = async () => {
    if (!limit.validity.valid) {
      page(2);
      limit.reportValidity();
      return;
    }
    if (!pattern.validity.valid) {
      page(1);
      pattern.reportValidity();
      return;
    }
    const settings = draft();
    let denied = false;
    try {
      if (
        isTauri() &&
        settings.notifications &&
        !preferences.notifications &&
        !(await allowAlerts())
      ) {
        settings.notifications = notifications.checked = false;
        denied = true;
      }
      if (isTauri()) await invoke("save_settings", { settings });
      preferences = settings;
      document.dispatchEvent(new Event("preferencesChanged"));
      prefs.close();
      notify(
        denied
          ? "Preferências salvas sem avisos. Confira as permissões do sistema."
          : "Preferências salvas",
      );
    } catch (e) {
      showError(String(e));
    }
  };
  return ready;
}

import { totals, type Outcome } from "./features";
import { size } from "./queue";
const theme = id<HTMLSelectElement>("theme"),
  accent = id<HTMLSelectElement>("accent"),
  pattern = id<HTMLInputElement>("pattern"),
  clipboard = id<HTMLInputElement>("watchClipboard");
function applyLook(theme = "", accent = "") {
  document.documentElement.dataset.theme = theme;
  document.documentElement.dataset.accent = accent;
}
theme.onchange = accent.onchange = () => applyLook(theme.value, accent.value);
id("resetLook").onclick = () => {
  theme.value = accent.value = "";
  applyLook();
};
const fields: Record<string, string> = {
  titulo: "Horizonte",
  posicao: "01",
  artista: "Aurora",
  album: "Amanhecer",
  id: "abcdefghijk",
  taxa: "192 kbps",
  resolucao: "1080p",
};
function example() {
  const input = pattern.value.trim();
  const text = input.replace(
    /\{(titulo|posicao|artista|album|id|taxa|resolucao)\}/g,
    (_, key) => fields[key],
  );
  const invalid = input && (input === text || /[{}<>:"/\\|?*]/.test(text));
  pattern.setCustomValidity(
    invalid ? "Insira pelo menos um campo e use separadores válidos." : "",
  );
  id("namePreview").textContent = invalid
    ? pattern.validationMessage
    : input
      ? [...text].slice(0, 100).join("") + ".mp4"
      : "Horizonte [ID] [1080p].mp4";
}
pattern.oninput = example;
id("nameDefault").onclick = () => {
  pattern.value = "";
  example();
};
for (const button of document.querySelectorAll<HTMLButtonElement>(
  "#tokens [data-field]",
)) {
  button.onclick = () => {
    const prefix =
      pattern.selectionStart &&
      pattern.value[pattern.selectionStart - 1] === "}"
        ? " - "
        : "";
    pattern.setRangeText(
      prefix + "{" + button.dataset.field + "}",
      pattern.selectionStart!,
      pattern.selectionEnd!,
      "end",
    );
    example();
    pattern.focus();
  };
}
const period = id<HTMLSelectElement>("period"),
  confirmation = id<HTMLDialogElement>("confirmStats");
let latest = 0;
async function statistics(reset = false) {
  const seq = ++latest;
  const stats = id("stats");
  try {
    const items = isTauri()
      ? await invoke<Outcome[]>("statistics", { reset })
      : [];
    if (seq !== latest) return;
    const values = totals(items, Number(period.value));
    stats.replaceChildren(
      ...Object.entries({
        "Volume salvo": size(values.bytes / 1e6),
        Itens: values.items,
        Concluídos: values.done,
        Falhas: values.errors,
      }).map(([title, value]) => {
        const node = document.createElement("div"),
          number = document.createElement("strong");
        number.textContent = String(value);
        node.append(title, number);
        return node;
      }),
    );
  } catch {
    stats.textContent = "Não foi possível acessar as estatísticas.";
  }
}
period.onchange = () => void statistics();
id("resetStats").onclick = () => confirmation.showModal();
id("keepStats").onclick = () => confirmation.close();
id("eraseStats").onclick = () => {
  confirmation.close();
  void statistics(true);
};
