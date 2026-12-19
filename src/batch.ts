import { scheduleField } from "./schedule";
import { invoke, isTauri } from "@tauri-apps/api/core";
import { preferences, choices, audio, rates } from "./preferences";
import {
  expand,
  prepare,
  applyGroup,
  requests,
  reviewPlan,
  type Interest,
  videos,
  resolutions,
  type Candidate,
  type Entry,
  type Item,
} from "./batch-model";
import "./batch.css";
import { selection } from "./features";
import { enqueue } from "./conflicts";

type Parsed = { urls: string[]; invalid: number; duplicates: number };
interface Playlist {
  title: string;
  entries: Entry[];
  playlist: boolean;
}
const get = <T extends HTMLElement = HTMLButtonElement>(id: string) =>
  document.getElementById(id)! as T;
const modal = get<HTMLDialogElement>("batch");
const links = get<HTMLTextAreaElement>("links");
const file = get<HTMLInputElement>("textFile");
let privateMode = false;
const all = get<HTMLInputElement>("markAll");
const format = get<HTMLSelectElement>("groupFormat");
const quality = get<HTMLSelectElement>("groupQuality");
const rows = get<HTMLDivElement>("batchRows");
const start = get("startBatch");
const inspect = get("inspectBatch");
const back = get("backToLinks");
const folder = get("batchFolder");
const pageSize = 40;
let items: Item[] = [];
let page = 0;
let picked = false;
let generation = 0;
let saving = false;
let completed: (count: number) => void;

const signals = new Map<Item, Interest>();
let timer: number | undefined;
let revision = 0;
let lastPlan = "[]";
function sendPlan(clear = false) {
  window.clearTimeout(timer);
  timer = undefined;
  const candidates = clear ? [] : reviewPlan(items, signals, privateMode);
  const key = JSON.stringify(candidates);
  if (key === lastPlan || !isTauri()) return;
  lastPlan = key;
  revision = Math.max(revision + 1, Date.now() * 1000);
  const sent = revision;
  // A speculative request must never prevent confirming or canceling the batch.
  void invoke("prepare_batch", { revision, candidates }).catch(() => {
    if (sent === revision) lastPlan = "";
  });
}
function schedulePlan(item?: Item, signal?: Interest) {
  if (privateMode || saving) return;
  if (item) {
    signals.delete(item);
    if (signal) signals.set(item, signal);
  }
  window.clearTimeout(timer);
  timer = window.setTimeout(() => sendPlan(), 300);
}
function resetPlan() {
  sendPlan(true);
  signals.clear();
}

function message(text = "", error = false) {
  const box = get("batchMessage");
  box.hidden = !text;
  box.textContent = text;
  box.classList.toggle("warning", error);
}
function review(active: boolean) {
  get("batchSource").hidden = inspect.hidden = active;
  get("batchReview").hidden = start.hidden = back.hidden = !active;
  modal.classList.toggle("review", active);
  message();
}
function folderLabel(text: string) {
  folder.querySelector("span")!.textContent = folder.title = text;
}
function setQuality(
  select: HTMLSelectElement,
  value: string,
  preferred?: string,
) {
  const original = value.startsWith("Original");
  const video = videos.includes(value);
  const list = original ? ["Original"] : video ? resolutions : rates;
  choices(
    select,
    list,
    preferred || (video ? preferences.quality : preferences.bitrate),
  );
  select.disabled = original;
  select.title = video
    ? "Resolução máxima"
    : original
      ? "Sem conversão"
      : "Taxa de saída";
}
function groupChanged() {
  setQuality(quality, format.value);
  get("groupLabel").textContent = quality.title;
}
format.onchange = groupChanged;

let delayed = false;
const batchTime = scheduleField("batchTime", (on) => {
  delayed = on;
  counts();
});
function counts() {
  const total = items.filter((t) => t.available).length;
  const n = items.filter((t) => t.checked).length;
  all.disabled = total === 0;
  all.checked = n > 0 && n === total;
  all.indeterminate = n > 0 && n < total;
  get("batchCount").textContent = n + " de " + total + " selecionados";
  start.textContent =
    (delayed ? "Agendar (" : "Baixar selecionados (") + n + ")";
  start.disabled = saving || !n || n > 300;
  get("applyGroup").disabled = !n;
  if (n > 300)
    message("A fila comporta até 300 tarefas. Marque menos itens.", true);
}
function clock(seconds: number | null) {
  if (!seconds) return "";
  const minutes = Math.floor(seconds / 60);
  return (
    (minutes >= 60 ? Math.floor(minutes / 60) + "h " : "") +
    (minutes % 60) +
    ":" +
    String(seconds % 60).padStart(2, "0")
  );
}

function renderRows() {
  rows.replaceChildren();
  const offset = page * pageSize;
  for (const [pos, item] of items.slice(offset, offset + pageSize).entries()) {
    const index = offset + pos + 1;
    const row = document.createElement("div");
    row.className = "batchItem";
    const label = document.createElement("label");
    const check = document.createElement("input");
    check.type = "checkbox";
    check.checked = item.checked;
    check.disabled = !item.available;
    check.onchange = () => {
      item.checked = check.checked;
      schedulePlan(item, check.checked ? "marked" : undefined);
      message();
      counts();
    };
    const thumb = document.createElement("img");
    thumb.loading = "lazy";
    thumb.alt = "";
    thumb.referrerPolicy = "no-referrer";
    if (item.available)
      thumb.src = "https://i.ytimg.com/vi/" + item.id + "/mqdefault.jpg";
    const copy = document.createElement("span");
    const name = document.createElement("strong");
    name.textContent =
      index + ". " + (item.title || item.id || "Vídeo indisponível");
    name.title = name.textContent;
    const detail = document.createElement("small");
    detail.textContent = !item.available
      ? "Indisponível"
      : [
          item.music ? "YouTube Music" : "",
          item.channel || (item.title ? "YouTube" : item.url),
          clock(item.seconds),
        ]
          .filter(Boolean)
          .join(" · ");
    detail.title = detail.textContent;
    copy.append(name, detail);
    label.append(check, thumb, copy);
    row.append(label);
    if (item.available) {
      const f = document.createElement("select");
      const q = document.createElement("select");
      f.setAttribute("aria-label", "Formato do item " + index);
      q.setAttribute("aria-label", "Qualidade do item " + index);
      choices(f, item.music ? audio : [...videos, ...audio], item.format);
      setQuality(q, item.format, item.quality);
      f.onchange = () => {
        item.format = f.value;
        setQuality(q, f.value);
        item.quality = q.value;
        schedulePlan(item, "edited");
      };
      q.onchange = () => {
        item.quality = q.value;
        schedulePlan(item, "edited");
      };
      row.append(f, q);
    } else row.classList.add("unavailable");
    rows.append(row);
  }
  rows.scrollTop = 0;
  const pages = Math.ceil(items.length / pageSize);
  get("batchPages").hidden = pages <= 1;
  get("pageNumber").textContent = "Página " + (page + 1) + " de " + pages;
  get("prevPage").disabled = page === 0;
  get("nextPage").disabled = page + 1 >= pages;
  counts();
}

get("nextPage").onclick = () => {
  page++;
  renderRows();
};
get("prevPage").onclick = () => {
  page--;
  renderRows();
};
all.onchange = () => {
  for (const row of items) row.checked = all.checked && row.available;
  signals.clear();
  schedulePlan();
  message();
  renderRows();
};
get("applyGroup").onclick = () => {
  const skipped = applyGroup(items, format.value, quality.value);
  message(
    skipped
      ? "Itens do YouTube Music mantidos em áudio."
      : "Opções aplicadas aos itens marcados.",
  );
  renderRows();
};
get("fileOpen").onclick = () => file.click();
file.onchange = async () => {
  const source = file.files?.[0];
  file.value = "";
  if (!source) return;
  const current = generation;
  try {
    if (!/\.txt$/i.test(source.name) || source.size > 1048576)
      throw new Error("Escolha um arquivo .txt de até 1 MiB.");
    const text = new TextDecoder("utf-8", { fatal: true }).decode(
      await source.arrayBuffer(),
    );
    if (current !== generation || !modal.open) return;
    links.value = [links.value.trim(), text.trim()].filter(Boolean).join("\n");
    message("Arquivo importado. Confira os links antes de analisar.");
  } catch (e) {
    message(
      e instanceof TypeError
        ? "Salve o arquivo em UTF-8 e tente de novo."
        : String(e),
      true,
    );
  }
};
folder.onclick = async () => {
  try {
    const dir = await invoke<string | null>("choose_folder");
    if (dir && modal.open) {
      picked = true;
      folderLabel(dir);
    }
  } catch (e) {
    message(String(e), true);
  }
};

async function analyze() {
  if (inspect.disabled) return;
  const current = ++generation;
  inspect.disabled = links.disabled = get("fileOpen").disabled = true;
  message("Verificando links…");
  try {
    if (!isTauri()) throw new Error("Abra o aplicativo para Windows.");
    const parsed = await invoke<Parsed>("parse_links", { text: links.value });
    if (generation !== current) return;
    const candidates: Candidate[] = [];
    const failed: string[] = [];
    let title = "";
    for (const url of parsed.urls) {
      if (!url.includes("/playlist?")) {
        candidates.push(...expand(url));
        continue;
      }
      message(
        "Listando vídeos da playlist " +
          new URL(url).searchParams.get("list") +
          "…",
      );
      try {
        const data = await invoke<Playlist>("analyze_link", { url });
        if (current !== generation) return;
        if (!data.playlist || !data.entries.length)
          throw new Error("Playlist vazia ou indisponível.");
        if (parsed.urls.length === 1) title = data.title;
        candidates.push(
          ...expand(url, data.entries).map((row) => ({
            ...row,
            playlist: data.title,
            albumInfo: new URL(url).searchParams
              .get("list")
              ?.startsWith("OLAK5uy_")
              ? {
                  name: data.title.replace(/^Album - /i, ""),
                  total: data.entries.length,
                  artist: data.entries.every(
                    (e) => e.channel === data.entries[0].channel,
                  )
                    ? data.entries[0].channel
                    : "",
                }
              : undefined,
          })),
        );
      } catch (err) {
        if (generation !== current) return;
        failed.push(url + " · " + String(err));
      }
    }
    if (!candidates.length)
      throw new Error(failed[0] || "Nenhum vídeo encontrado.");
    const prepared = prepare(candidates, preferences);
    items = prepared.items;
    const duplicates = parsed.duplicates + prepared.duplicates;
    const missing = items.filter((item) => !item.available).length;
    get("batchName").textContent = title || "Revisar downloads";
    get("batchNotice").textContent = [
      "Cada vídeo usa a melhor resolução disponível até o limite escolhido.",
      !privateMode &&
        "O app pode consultar formatos dos itens marcados durante a revisão.",
      duplicates && duplicates + " repetido(s)",
      parsed.invalid && parsed.invalid + " inválido(s)",
      missing && missing + " indisponível(is)",
      failed.length &&
        failed.length + " playlist(s) ignorada(s) · " + failed[0],
    ]
      .filter(Boolean)
      .join(" · ");
    const onlyMusic = items.every((item) => item.music || !item.available);
    choices(
      format,
      onlyMusic ? audio : [...videos, ...audio],
      onlyMusic || preferences.sound ? preferences.audio : preferences.video,
    );
    groupChanged();
    page = 0;
    review(true);
    schedulePlan();
    renderRows();
    if (missing === items.length)
      message("Não há itens disponíveis nesta lista.", true);
  } catch (err) {
    if (current === generation)
      message(String(err).replace(/^Error: /, ""), true);
  } finally {
    if (current === generation)
      inspect.disabled = links.disabled = get("fileOpen").disabled = false;
  }
}
inspect.onclick = analyze;
back.onclick = () => {
  resetPlan();
  review(false);
  links.focus();
};
start.onclick = async () => {
  if (saving || start.disabled) return;
  // A quick confirmation should start directly without a redundant lookup.
  window.clearTimeout(timer);
  if (lastPlan !== "[]" || signals.size) sendPlan();
  saving = start.disabled = true;
  get("batchReview").inert = true;
  back.disabled = true;
  message("Salvando a seleção na fila…");
  try {
    const captions = selection(
      get<HTMLSelectElement>("batchCaptionFormat").value,
      get<HTMLInputElement>("manualCodes").value,
      get<HTMLInputElement>("autoCodes").value,
    );
    const ids = await enqueue<number[]>("start_batch", {
      items: requests(items, privateMode).map((item) => ({
        ...item,
        request: {
          ...item.request,
          captions: videos.includes(item.request.format) ? captions : undefined,
        },
      })),
      scheduledAt: batchTime.value(),
      usePicked: picked,
    });
    if (ids === null) return;
    modal.close();
    completed(ids.length);
  } catch (e) {
    message(String(e), true);
  } finally {
    saving = start.disabled = back.disabled = false;
    get("batchReview").inert = false;
  }
};
get("batchClose").onclick = get("batchCancel").onclick = () => {
  if (!saving) modal.close();
};
modal.oncancel = (event) => {
  if (saving) event.preventDefault();
};
modal.onclose = () => {
  resetPlan();
  generation++;
  rows.replaceChildren();
  items = [];
  if (isTauri()) {
    void invoke("cancel_analysis");
    void invoke("clear_picked");
  }
};
export function openBatch(
  source: string,
  auto: boolean,
  incognito: boolean,
  done: (n: number) => void,
) {
  if (modal.open) return;
  generation++;
  completed = done;
  picked = false;
  const p = preferences;
  folderLabel(
    p.audioFolder
      ? "Vídeos em " + p.folder + " · Áudio em " + p.audioFolder
      : p.folder,
  );
  privateMode = incognito;
  batchTime.reset(incognito);
  get("batchHeading").textContent = incognito
    ? "Download em lote · Incógnito"
    : "Download em lote";
  get<HTMLDetailsElement>("batchCaptions").open = false;
  get<HTMLInputElement>("manualCodes").value = get<HTMLInputElement>(
    "autoCodes",
  ).value = "";
  links.value = source;
  inspect.disabled = links.disabled = get("fileOpen").disabled = false;
  review(false);
  modal.showModal();
  if (auto) void analyze();
  else links.focus();
}
