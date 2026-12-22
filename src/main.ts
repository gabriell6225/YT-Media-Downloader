import { setupUpdates, installedAppVersion } from "./updates";
import { clock, setupClip } from "./clip";
import { scheduleField } from "./schedule";
import "@fontsource-variable/inter";
import "./style.css";
import { failure } from "./errors";
import { watch } from "./clipboard";
import { languages, showCaptions, captions, type Language } from "./captions";
import { readText, writeText } from "@tauri-apps/plugin-clipboard-manager";
import { diagnostics } from "./diagnostics";
import { queueView } from "./windowed";
import "./dialogs.css";
import { needsBatch } from "./batch-model";
import { openBatch } from "./batch";
import {
  preferences,
  audio,
  choices,
  rates,
  initPreferences,
} from "./preferences";
import { setupTracks, height, type Track } from "./advanced";
import {
  createElement,
  Settings,
  Palette,
  ChartColumn,
  Minus,
  Square,
  X,
  Link2,
  Clipboard,
  Plus,
  Search,
  Pause,
  FolderOpen,
  Play,
  EllipsisVertical,
  Music2,
  Video,
  ArrowDown,
  Clock3,
  CircleCheck,
  Info,
  Trash2,
  ListMinus,
  Power,
  ListChecks,
  ListX,
  Gauge,
  ChevronsUp,
  RefreshCw,
  Download,
  CirclePause,
  type IconNode,
} from "lucide";
import { isTauri, invoke } from "@tauri-apps/api/core";
import { getCurrentWindow } from "@tauri-apps/api/window";

import { decimal, size, eta, states, type Filter, type Media } from "./queue";

const $ = <T extends HTMLElement = HTMLElement>(selector: string) =>
  document.querySelector<T>(selector)!;
const input = (id: string) => $<HTMLInputElement>(id);
const icons = {
  Clock3,
  CirclePause,
  Power,
  ListChecks,
  ListX,
  Gauge,
  ChevronsUp,
  Music2,
  Download,
  Settings,
  Palette,
  ChartColumn,
  Minus,
  Square,
  X,
  Link2,
  Clipboard,
  Plus,
  Search,
  FolderOpen,
  Info,
  Video,
  Trash2,
  ListMinus,
  RefreshCw,
};
const glyphs = new Map<IconNode, string>();
function icon(node: IconNode) {
  let markup = glyphs.get(node);
  if (!markup) {
    markup = createElement(node, { "aria-hidden": "true" }).outerHTML;
    glyphs.set(node, markup);
  }
  return markup;
}
document.querySelectorAll<HTMLElement>("[data-icon]").forEach((el) => {
  el.replaceWith(
    createElement(icons[el.dataset.icon as keyof typeof icons], {
      "aria-hidden": "true",
    }),
  );
});

let timer: number;
function notify(message: string) {
  const toast = $("#toast");
  toast.textContent = message;
  toast.hidden = false;
  clearTimeout(timer);
  timer = window.setTimeout(() => (toast.hidden = true), 3500);
}
if (isTauri()) {
  $("#window-controls").hidden = false;
  const win = getCurrentWindow();
  $("#min").onclick = () => win.minimize();
  $("#max").onclick = () => win.toggleMaximize();
  $("#close").onclick = () => win.close();
}
async function openDownloads(id: number | null = null) {
  if (!isTauri())
    return notify("Abra o aplicativo desktop para acessar a pasta Downloads.");
  try {
    await invoke("open_folder", { id });
  } catch {
    notify("Não foi possível abrir a pasta.");
  }
}
$("#folder").onclick = () => openDownloads();

let incognito = false;
const privateMode = $("#privateMode");
privateMode.onclick = () => {
  incognito = !incognito;
  watchLinks();
  privateMode.setAttribute("aria-pressed", String(incognito));
  privateMode.title = (incognito ? "Desativar" : "Ativar") + " modo incógnito";
  $("#privateMode span").hidden = $("#privateNote").hidden = !incognito;
  if (!incognito) notify("Novos downloads voltarão ao histórico.");
};
function watchLinks() {
  watch(isTauri() && preferences.watchClipboard && !incognito, (link) => {
    url.value = link;
    void showOptions();
  });
}
const ready = initPreferences(notify);
void ready.then(() => setupUpdates(preferences.autoUpdates, notify));
void ready.then(watchLinks);
if (isTauri()) {
  let checkingCleanup = false;
  const checkCleanup = async () => {
    if (checkingCleanup) return;
    checkingCleanup = true;
    try { $("#privateCleanupNote").hidden = !(await invoke<boolean>("retry_private_cleanup")); }
    catch { /* A closing window may no longer have IPC. */ }
    finally { checkingCleanup = false; }
  };
  void checkCleanup();
  window.setInterval(checkCleanup, 5000);
}
document.addEventListener("preferencesChanged", () => {
  watchLinks();
  render();
  void sync();
});
function globalRate() {
  return preferences.bandwidth
    ? (preferences.bandwidth / 125000).toLocaleString("pt-BR", {
        maximumSignificantDigits: 5,
      }) + " Mbps"
    : "Sem limite";
}
function speed(mb: number) {
  return mb > 0 && mb < 1
    ? decimal(mb * 1000) + " kB/s"
    : decimal(mb) + " MB/s";
}
let queue: Media[] = [];
let filter: Filter = "all";
let selected: Media;
const list = $("#list"),
  menu = $("#menu"),
  query = input("#query");
const pauseAll = $<HTMLButtonElement>("#pauseAll");

const escapeText = (s: string) =>
  s
    .replaceAll("&", "&amp;")
    .replaceAll("<", "&lt;")
    .replaceAll(">", "&gt;")
    .replaceAll('"', "&quot;");

function scheduledLabel(m: Media) {
  return new Date(m.scheduled_at!).toLocaleString("pt-BR", {
    dateStyle: "short",
    timeStyle: "short",
  });
}
function metrics(m: Media) {
  if (m.state === "scheduled")
    return (
      '<div class="metrics"><b>' +
      icon(Clock3) +
      "Agendado para " +
      scheduledLabel(m) +
      "</b></div>"
    );
  if (m.state === "error") {
    const [title, tip] = failure(m.error ?? "");
    return `<div class="metrics failed" title="${tip}"><b>${title}</b><span>${tip}</span></div>`;
  }
  if (m.state === "done")
    return `<div class="metrics"><b>${icon(CircleCheck)}Concluído</b><span class="dot"></span>${m.completed > 1 ? m.completed + " arquivos" : size(m.mb)}${m.audio_warning || m.caption_warning ? '<span class="warning">' + escapeText(m.audio_warning || m.caption_warning || "") + "</span>" : ""}</div>`;
  const paused = m.state === "paused";
  const loading = !paused && m.phase !== "Baixando";
  const detail = paused
    ? icon(CirclePause) + "Pausado"
    : loading
      ? escapeText(m.phase)
      : icon(ArrowDown) + speed(m.speed);
  return `<div class="track"><div style="width:${m.percent}%"></div></div>
    <div class="metrics">
      <b>${Math.floor(m.percent)}%</b>
      <span>${size(m.received)}${m.mb ? " de " + size(m.mb) : ""}</span>
      <span class="speed">${detail}</span>${!loading && !paused && m.eta != null ? `<span class="eta">${icon(Clock3)}${eta(m.eta)}</span>` : ""}
    </div>`;
}
function row(m: Media) {
  const mediaIcon = audio.includes(m.format) ? Music2 : Video;
  const [action, symbol] =
    m.state === "active"
      ? (["Pausar", Pause] as const)
      : m.state !== "done"
        ? ([
            m.state === "scheduled"
              ? "Iniciar agora"
              : m.state === "error"
                ? "Tentar novamente"
                : "Retomar",
            Play,
          ] as const)
        : (["Abrir pasta", FolderOpen] as const);
  return `<article class="${m.state}" data-id="${m.id}">
    <div class="thumb">${m.thumbnail ? `<img src="${escapeText(m.thumbnail)}" referrerpolicy="no-referrer" alt=""><small>${m.clip ? clock(m.clip.end - m.clip.start) : escapeText(m.duration || "")}</small>` : icon(mediaIcon)}</div>
    <div class="content">
      <h3 title="${escapeText(m.title)}">${escapeText(m.title)}</h3>
      <div class="meta">${m.clip ? '<b class="flag clipFlag">' + clock(m.clip.start) + " – " + clock(m.clip.end) + "</b>" : ""}${m.priority ? '<b class="flag">Prioridade</b>' : ""}${m.private ? '<b class="flag private">Incógnito</b>' : ""}<span>${escapeText(m.channel)}</span><span class="dot"></span>
        <span class="tag">${icon(mediaIcon)} ${m.format}</span><span class="quality">${m.quality}</span>
      </div>
      <div class="progress">${metrics(m)}</div>
    </div>
    <div class="actions">
      <button class="action" title="${action}">${icon(symbol)}</button>
      <button class="more" title="Mais opções" aria-haspopup="true">${icon(EllipsisVertical)}</button>
    </div>
  </article>`;
}
const paintList = queueView(list, $("main"), row, metrics);
const lastMarkup = new WeakMap<HTMLElement, string>();
function update(element: HTMLElement, html: string) {
  if (lastMarkup.get(element) !== html) {
    element.innerHTML = html;
    lastMarkup.set(element, html);
  }
}
function render() {
  update(
    $("nav"),
    (Object.keys(states) as Filter[])
      .filter(
        (key) =>
          (key !== "error" && key !== "scheduled") ||
          filter === key ||
          queue.some((m) => m.state === key),
      )
      .map(
        (key) =>
          `<button data-filter="${key}" aria-pressed="${filter === key}">${states[key]}<span>${queue.filter((m) => key === "all" || m.state === key).length}</span></button>`,
      )
      .join(""),
  );
  const active = queue.filter((m) => m.state === "active");
  $("#clearDone").hidden = !queue.some((m) => m.state === "done");
  pauseAll.disabled = !queue.some(
    (m) => m.state === "active" || m.state === "paused",
  );
  update(
    pauseAll,
    active.length || pauseAll.disabled
      ? icon(Pause) + "Pausar todos"
      : icon(Play) + "Retomar todos",
  );
  const term = query.value.trim().toLowerCase();
  const visible = queue.filter(
    (m) =>
      (filter === "all" || m.state === filter) &&
      (!term ||
        [m.title, m.channel, m.format, m.quality, m.url]
          .join(" ")
          .toLowerCase()
          .includes(term)),
  );
  paintList(
    visible,
    `<div class="empty">${icon(query.value ? Search : Download)}${query.value ? "Nenhum resultado encontrado" : queue.length ? "Nenhum download nesta lista" : "Cole um link para começar"}</div>`,
  );
  const count = active.filter(
    (m) => m.transferring ?? m.phase !== "Na fila",
  ).length;
  update(
    $("#status"),
    `<span class="light ${count ? "on" : ""}"></span>${count === 1 ? "1 download ativo" : count + " downloads ativos"}<span class="divider"></span>${icon(ArrowDown)}${speed(active.reduce((sum, m) => sum + m.speed, 0))}${preferences.bandwidth ? '<span class="divider"></span><span class="ceiling">Limite global · ' + globalRate() + "</span>" : ""}`,
  );
}
import { alertTracker } from "./alerts";
import { sendAlerts } from "./notifications";
import { enqueue } from "./conflicts";
const track = alertTracker();
let revision = 0;
async function refresh(version: number) {
  const next = await invoke<Media[]>("list_downloads");
  if (version !== revision) return;
  const messages = track(next);
  if (preferences.notifications) void sendAlerts(messages);
  queue = next;
  if (info.open && selected) {
    const latest = queue.find((m) => m.id === selected.id);
    if (latest) showDetails(latest);
    else info.close();
  }
  if (selected) selected = queue.find((m) => m.id === selected.id) ?? selected;
  render();
}
let pending: number | undefined;
async function sync({ reportError = true, retryDelay = 500 } = {}) {
  const version = ++revision;
  window.clearTimeout(pending);
  try {
    await refresh(version);
  } catch (err) {
    if (version !== revision) return;
    if (reportError) notify(String(err));
    // Even an idle snapshot can be stale after a control. Retry only the
    // read, keeping the original error visible until the backend recovers.
    pending = window.setTimeout(
      () => sync({ reportError: false, retryDelay: Math.min(retryDelay * 2, 8000) }),
      retryDelay,
    );
    return;
  }
  if (version !== revision) return;
  if (queue.some((m) => m.state === "active"))
    pending = window.setTimeout(sync, 500);
  else if (queue.some((m) => m.state === "scheduled"))
    pending = window.setTimeout(sync, 1500);
}
async function control(
  action: "pause" | "resume" | "remove" | "prioritize" | "clear",
  id: number | null,
) {
  let failed = false;
  try {
    await invoke("control_download", { id, action });
    if (action === "prioritize" && !selected?.priority) $("main").scrollTop = 0;
  } catch (e) {
    failed = true;
    notify(String(e));
  }
  // A pause can take effect even if saving failed. Keep the original error visible.
  await sync({ reportError: !failed });
}

$("nav").onclick = (e) => {
  const button = (e.target as Element).closest("button");
  if (button) {
    filter = button.dataset.filter as Filter;
    $("main").scrollTop = 0;
    render();
  }
};
pauseAll.onclick = () => {
  void control(
    queue.some((m) => m.state === "active") ? "pause" : "resume",
    null,
  );
};
function search(open: boolean) {
  $("#find").hidden = !open;
  $("#tools").hidden = $("nav").hidden = open;
  if (open) query.focus();
  else {
    query.value = "";
    render();
  }
}
$("#search").onclick = () => search(true);
$("#clear").onclick = () => search(false);
query.oninput = render;
function hint(item: Media, interest: "dwell" | "menu" | "details") {
  if (
    !isTauri() ||
    item.private ||
    item.state !== "active" ||
    item.transferring ||
    item.priority
  )
    return;
  void invoke("hint_download", { id: item.id, interest }).catch(() => {});
}
// Deliberate dwell, not incidental pointer movement while scrolling.
let hoverTimer: number;
list.addEventListener("pointerover", (event) => {
  const row = (event.target as Element).closest("article");
  if (
    !row ||
    (event.relatedTarget instanceof Node && row.contains(event.relatedTarget))
  )
    return;
  window.clearTimeout(hoverTimer);
  hoverTimer = window.setTimeout(() => {
    if (
      !row.isConnected ||
      !row.matches(":hover") ||
      document.querySelector("dialog[open]") ||
      !document.hasFocus()
    )
      return;
    const item = queue.find((m) => m.id === Number(row.dataset.id));
    if (item) hint(item, "dwell");
  }, 1400);
});
list.addEventListener("pointerleave", () => window.clearTimeout(hoverTimer));
let menuScroll = 0;
list.onclick = (e) => {
  const btn = (e.target as Element).closest("button");
  if (!btn) return;
  const m = queue.find(
    (item) => item.id === Number(btn.closest("article")!.dataset.id),
  )!;
  if (btn.classList.contains("action")) {
    if (m.state === "scheduled") return void changeTime(m.id, null, true);
    if (m.state === "done") return openDownloads(m.id);
    void control(m.state === "active" ? "pause" : "resume", m.id);
  } else {
    const close = selected === m && !menu.hidden;
    selected = m;
    window.clearTimeout(hoverTimer);
    if (!close) hint(m, "menu");
    $("#editTime").hidden = m.state !== "scheduled" && m.state !== "paused";
    $("#editTime span").textContent =
      m.state === "paused" ? "Agendar download" : "Editar horário";
    $("#unschedule").hidden = m.state !== "scheduled";
    $("#prioritize").hidden = m.state !== "active";
    $("#prioritize span").textContent = m.priority
      ? "Remover prioridade"
      : "Priorizar";
    $("#recycle").hidden = m.state !== "done";
    menuScroll = $("main").scrollTop;
    menu.hidden = close;
    const rect = btn.getBoundingClientRect();
    menu.style.right = innerWidth - rect.right + "px";
    menu.style.top =
      (rect.bottom + menu.offsetHeight > innerHeight - 8
        ? rect.top - menu.offsetHeight
        : rect.bottom) + "px";
  }
};
document.addEventListener("click", (e) => {
  if (!(e.target as Element).closest(".more")) menu.hidden = true;
});
$("main").onscroll = () => {
  window.clearTimeout(hoverTimer);
  if ($("main").scrollTop !== menuScroll) menu.hidden = true;
};
document.onkeydown = (e) => {
  if (document.querySelector("dialog[open]")) return;
  if (e.key === "Escape") {
    if (!menu.hidden) menu.hidden = true;
    else if (!$("#find").hidden) search(false);
  }
  if ((e.ctrlKey || e.metaKey) && e.key === "f") {
    e.preventDefault();
    search(true);
  }
};
const clearDialog = $<HTMLDialogElement>("#clearDialog");
$("#clearDone").onclick = () => clearDialog.showModal();
$("#keepDone").onclick = () => clearDialog.close();
$("#confirmClear").onclick = () => {
  clearDialog.close();
  void control("clear", null);
};
$("#prioritize").onclick = async () => {
  const button = $<HTMLButtonElement>("#prioritize");
  if (button.disabled) return;
  button.disabled = true;
  try {
    await control("prioritize", selected.id);
  } finally {
    button.disabled = false;
  }
};
$("#recycle").onclick = async () => {
  try {
    await invoke("recycle_download", { id: selected.id });
    await sync();
  } catch (e) {
    notify(String(e));
  }
};
$("#remove").onclick = () => {
  void control("remove", selected.id);
};
const info = $<HTMLDialogElement>("#info");
$("#info button").onclick = () => info.close();
const copyTiming = $<HTMLButtonElement>("#copyTiming");
copyTiming.onclick = async () => {
  const text = $("#measurements").textContent;
  if (!text) return;
  try {
    if (isTauri()) await writeText(text);
    else await navigator.clipboard.writeText(text);
    copyTiming.textContent = "Diagnóstico copiado";
  } catch {
    copyTiming.textContent = "Selecione as medições acima e use Ctrl+C";
  }
};
function showDetails(m: Media) {
  const report = diagnostics(m, installedAppVersion);
  $("#performance").hidden = !report;
  if ($("#measurements").textContent !== report)
    $("#measurements").textContent = report;

  $("#description").textContent = [
    m.title,
    m.url || m.channel,
    m.clip
      ? "Recorte " +
        (m.clip.precise ? "preciso" : "rápido") +
        " · " +
        clock(m.clip.start) +
        " – " +
        clock(m.clip.end) +
        " · " +
        clock(m.clip.end - m.clip.start)
      : null,
    m.format + " • " + m.quality + " • " + size(m.mb),
    m.state === "scheduled"
      ? "Agendado para " + scheduledLabel(m)
      : states[m.state] + " (" + Math.floor(m.percent) + "%)",
    m.selection
      ? [
          m.selection.video && "Vídeo #" + m.selection.video,
          m.selection.audio && "Áudio #" + m.selection.audio,
        ]
          .filter(Boolean)
          .join(" · ")
      : null,
    m.error ? failure(m.error).join(" · ") : null,
    m.error && !m.private ? "Diagnóstico técnico · " + m.error : null,
    m.audio_warning,
    m.caption_warning,
    ...(m.files ?? []).filter((f) => /\.(vtt|srt)$/i.test(f)),
    m.state === "active" ? m.phase : null,
    !m.timing && !m.private && m.first_progress_ms != null
      ? "Do início da tarefa ao primeiro progresso · " +
        m.first_progress_ms +
        " ms"
      : null,
    !m.timing && !m.private && m.first_progress_ms != null
      ? m.cache_hit
        ? "Análise reutilizada"
        : "Análise feita ao iniciar"
      : null,
    m.state === "active" ? "Limite global · " + globalRate() : null,
    m.private ? "Modo incógnito" : null,
    m.metadata ? "Inclusão de metadados ativada" : null,
    m.file || m.destination,
    m.completed > 1 ? m.completed + " arquivos" : null,
  ]
    .filter(Boolean)
    .join("\n");
}
$("#details").onclick = () => {
  hint(selected, "details");
  copyTiming.textContent = "Copiar diagnóstico sem dados pessoais";
  showDetails(selected);
  info.showModal();
};

const url = input("#url"),
  link = input("#link");
const options = $<HTMLDialogElement>("dialog");
const format = $<HTMLSelectElement>("#format"),
  quality = $<HTMLSelectElement>("#quality");
const clip = setupClip();
$("#clipBox").addEventListener("input", () => problem());
const submit = $<HTMLButtonElement>("#submit");
let advanced = false,
  exact: ReturnType<typeof setupTracks>;
function destination(sound: boolean) {
  showCaptions(sound);
  clip.format(
    advanced && preview && !$("#streams").hidden
      ? $<HTMLSelectElement>("#output").value
      : format.value,
  );
  if (!picked)
    setFolder((sound && preferences.audioFolder) || preferences.folder);
}
function renderMode() {
  const show = advanced && !!preview && !preview.playlist;
  $("#streams").hidden = !show;
  exact = show
    ? setupTracks(preview!.tracks, isMusic(), destination)
    : undefined;
  $("#streams").hidden = !exact;
  options.classList.toggle("wide", !!exact);
  $("#basic").hidden = !!exact;
  $("#advanced").setAttribute("aria-pressed", String(advanced));
  $("#simple").setAttribute("aria-pressed", String(!advanced));
  if (exact) clip.format(exact().format);
  if (!exact) {
    qualities();
    if (advanced && preview) {
      $("#hint").hidden = false;
      $("#hint").textContent = preview.playlist
        ? "Playlists usam o modo simples. A resolução máxima vale para cada vídeo."
        : "Faixas individuais indisponíveis. Use o modo simples ou atualize a prévia.";
    }
  } else $("#hint").hidden = true;
}
$("#output").addEventListener("change", () =>
  clip.format($<HTMLSelectElement>("#output").value),
);
$("#simple").onclick = () => {
  advanced = false;
  renderMode();
};
$("#advanced").onclick = () => {
  advanced = true;
  renderMode();
};
interface Preview {
  captions?: Language[];
  title: string;
  channel: string;
  duration: string;
  thumbnail: string | null;
  playlist: boolean;
  tracks: Track[];
  mp4: number[];
  webm: number[];
}
let preview: Preview | undefined,
  picked = false,
  analysis = 0,
  debounce: number;
function isMusic() {
  try {
    return (
      !link.disabled &&
      new URL(link.value.trim()).hostname === "music.youtube.com"
    );
  } catch {
    return false;
  }
}
function problem(message = "") {
  $("#problem").hidden = !message;
  $("#problem").textContent = message;
}
function qualities() {
  const music = isMusic();
  const sound = audio.includes(format.value);
  destination(sound);
  const heights =
    format.value === "MKV"
      ? [
          ...new Set(
            preview?.tracks
              .filter(
                (t) =>
                  t.video &&
                  t.height &&
                  (t.audio || preview?.tracks.some((a) => !a.video && a.audio)),
              )
              .map((t) => t.height!),
          ),
        ].sort((a, b) => b - a)
      : format.value === "MP4"
        ? preview?.mp4
        : preview?.webm;
  const original = format.value.startsWith("Original");
  const values = original
    ? ["Original"]
    : sound
      ? rates
      : preview && !preview.playlist
        ? heights!.map((h) => (h === 2160 ? "4K" : h + "p"))
        : ["4K", "1440p", "1080p", "720p", "480p", "360p"];
  quality.replaceChildren(...values.map((v) => new Option(v, v)));
  if (sound && !original) quality.value = preferences.bitrate;
  if (!sound)
    quality.value =
      values.find((v) => height(v) <= height(preferences.quality)) ||
      values[values.length - 1];
  $("#qualityLabel").hidden = original;
  $("#basic").classList.toggle("single", original);
  $("#qualityLabel span").textContent = sound
    ? "Taxa de bits"
    : preview && !preview.playlist
      ? "Resolução"
      : "Resolução máxima";
  $("#hint").textContent =
    (music ? "YouTube Music • Somente áudio. " : "") +
    (preview?.playlist ? "A playlist inteira será baixada. " : "") +
    (original
      ? format.value === "Original otimizado"
        ? "Copia o áudio sem recodificar. Opus em WebM vira .opus. Capa e dados são opcionais."
        : "Mantém a faixa de áudio sem conversão."
      : sound
        ? "A taxa de saída depende da qualidade da fonte."
        : "");
  $("#hint").hidden = !$("#hint").textContent;
}
function formats() {
  const values = [...audio];
  if (!isMusic()) {
    if (
      !preview ||
      preview.playlist ||
      preview.tracks.some(
        (t) =>
          t.video &&
          (t.audio || preview?.tracks.some((a) => !a.video && a.audio)),
      )
    )
      values.unshift("MKV");
    if (!preview || preview.playlist || preview.webm.length)
      values.unshift("WEBM");
    if (!preview || preview.playlist || preview.mp4.length)
      values.unshift("MP4");
  }
  const preferred =
    preferences.sound || isMusic() ? preferences.audio : preferences.video;
  choices(
    format,
    values,
    format.value && values.includes(format.value) ? format.value : preferred,
  );
  renderMode();
}
format.onchange = qualities;
const photo = $<HTMLImageElement>("#photo");
photo.onerror = () => (photo.hidden = true);
let early: { url: string; promise: Promise<Preview> } | undefined;
let prepareTimer: number;
function prepareLink() {
  const value = url.value.trim();
  clearTimeout(prepareTimer);
  if (early?.url === value) return;
  if (early && isTauri()) void invoke("cancel_analysis");
  early = undefined;
  if (!isTauri() || !value || needsBatch(value)) return;
  let parsed: URL;
  try {
    parsed = new URL(value);
  } catch {
    return;
  }
  const id =
    parsed.hostname === "youtu.be"
      ? parsed.pathname.slice(1)
      : parsed.searchParams.get("v") || parsed.pathname.split("/")[2];
  if (
    !/^[\w-]{11}$/.test(id || "") ||
    ![
      "youtube.com",
      "m.youtube.com",
      "www.youtube.com",
      "music.youtube.com",
      "youtu.be",
    ].includes(parsed.hostname)
  )
    return;
  prepareTimer = window.setTimeout(() => {
    if (
      options.open ||
      url.value.trim() !== value ||
      document.querySelector("dialog[open]")
    )
      return;
    const promise = invoke<Preview>("analyze_link", { url: value });
    const entry = { url: value, promise };
    early = entry;
    // Only share the in-flight request. Completed results use the bounded Rust cache.
    const release = () => {
      if (early === entry) early = undefined;
    };
    void promise.then(release, release);
  }, 0);
}
url.oninput = prepareLink;
function analyze(delay = 300) {
  const generation = ++analysis;
  clearTimeout(debounce);
  problem();
  preview = undefined;
  clip.reset();
  languages();
  photo.hidden = true;
  photo.removeAttribute("src");
  $("#duration").textContent = "";
  $("#retry").hidden = true;
  const value = link.value.trim();
  if (needsBatch(value)) {
    submit.disabled = true;
    $("#mediaTitle").textContent = "Playlist ou vários links";
    $("#author").textContent = "Abrindo a seleção de vídeos…";
    debounce = window.setTimeout(() => {
      if (generation === analysis && options.open) void batch(value, true);
    }, 500);
    return;
  }

  $("#mediaTitle").textContent = value
    ? "Consultando o YouTube…"
    : "Prévia da mídia";
  $("#author").textContent = value
    ? "Buscando miniatura e formatos disponíveis"
    : "Cole um link para ver as opções disponíveis.";
  $("#cover").classList.toggle("loading", !!value);
  submit.disabled = false;
  formats();
  if (!value) return;
  submit.disabled = true;
  debounce = window.setTimeout(async () => {
    try {
      if (!isTauri())
        throw new Error("Abra a versão para Windows para consultar o YouTube.");
      const data = await (early?.url === value
        ? early.promise
        : invoke<Preview>("analyze_link", { url: value }));
      if (generation !== analysis) return;
      if (data.playlist) {
        void batch(value, true);
        return;
      }
      preview = data;
      clip.reset(data.duration);
      languages(data.captions);
      $("#retry").hidden = false;
      $("#mediaTitle").textContent = data.title || "YouTube";
      $("#author").textContent = [
        data.playlist ? "Playlist" : "",
        data.channel || "YouTube",
      ]
        .filter(Boolean)
        .join(" • ");
      if (data.thumbnail) {
        photo.src = data.thumbnail;
        photo.hidden = false;
      }
      $("#duration").textContent = data.duration;
      formats();
    } catch (e) {
      if (generation !== analysis) return;
      $("#mediaTitle").textContent = "Prévia indisponível";
      $("#author").textContent = String(e).replace(/^Error: /, "");
      $("#retry").hidden = false;
      $("#hint").hidden = false;
      $("#hint").textContent =
        "Você pode tentar novamente ou iniciar com a qualidade máxima selecionada.";
    } finally {
      if (generation === analysis) {
        submit.disabled = false;
        $("#cover").classList.remove("loading");
      }
    }
  }, delay);
}
$("#retry").onclick = () => analyze(0);
function setFolder(path: string) {
  $("#directory").textContent = path;
  $("#choose").title = path;
}
$("#choose").onclick = async () => {
  try {
    const path = await invoke<string | null>("choose_folder");
    if (path) {
      picked = true;
      setFolder(path);
    }
  } catch {
    problem("Não foi possível abrir o seletor de pastas.");
  }
};
async function batch(source: string, auto: boolean) {
  await ready;
  if (options.open) {
    await new Promise<void>((resolve) => {
      options.addEventListener("close", () => resolve(), { once: true });
      options.close();
    });
  }
  openBatch(source, auto, incognito, (count) => {
    url.value = "";
    filter = "all";
    search(false);
    $("main").scrollTop = 0;
    void sync();
    notify(
      count
        ? count + " download(s) na fila."
        : "Todos os itens repetidos foram ignorados.",
    );
  });
}
$("#bulk").onclick = () => void batch(url.value.trim(), false);
for (const input of [url, link]) {
  input.onpaste = (event: ClipboardEvent) => {
    const text = event.clipboardData?.getData("text/plain").trim();
    if (text && /\s/.test(text)) {
      event.preventDefault();
      void batch(text, true);
    }
  };
}
async function showOptions() {
  if (needsBatch(url.value)) return batch(url.value.trim(), true);
  await ready;
  advanced = preferences.advanced;
  link.value = url.value.trim();
  format.replaceChildren();
  $("#options h2").textContent = incognito
    ? "Novo · Incógnito"
    : "Novo download";
  picked = false;
  singleTime.reset(incognito);
  options.showModal();
  analyze(0);
  link.focus();
}
options.onclose = () => {
  analysis++;
  clearTimeout(debounce);
  if (isTauri()) {
    void invoke("cancel_analysis");
    void invoke("clear_picked");
  }
};
$("#paste").onclick = async () => {
  url.focus();
  try {
    const value = await (isTauri()
      ? readText()
      : navigator.clipboard.readText());
    if (/\s/.test(value.trim())) void batch(value.trim(), true);
    else if (value.trim()) {
      url.value = value.trim();
      prepareLink();
    } else notify("Área de transferência vazia.");
  } catch {
    notify("Use Ctrl+V ou ⌘V para colar o link.");
  }
};

$("#add").onsubmit = (e) => {
  e.preventDefault();
  void showOptions();
};
$("#cancel").onclick = () => options.close();
link.oninput = (event) => {
  format.replaceChildren();
  analyze((event as InputEvent).inputType === "insertFromPaste" ? 0 : 300);
};
$("#options").onsubmit = async (e) => {
  e.preventDefault();
  if (needsBatch(link.value)) return batch(link.value.trim(), true);
  if (submit.disabled) return;
  const request = {
    ...(exact ? exact() : { format: format.value, quality: quality.value }),
    private: incognito,
  };
  submit.disabled = true;
  try {
    if (!isTauri()) throw new Error("Use o aplicativo para Windows.");
    const id = await enqueue<number>("start_download", {
      request: {
        ...request,
        clip: clip.value(),
        captions: captions(),
        url: link.value.trim(),
      },
      scheduledAt: singleTime.value(),
      usePicked: picked,
    });
    if (id === null) return;
    url.value = "";
    filter = "all";
    search(false);
    $("main").scrollTop = 0;
    await sync();
    options.close();
  } catch (error) {
    problem(error instanceof Error ? error.message : String(error));
  } finally {
    submit.disabled = false;
  }
};
render();
if (isTauri())
  void ready.then(() => {
    render();
    return sync();
  });

const singleTime = scheduleField(
  "singleTime",
  (on) => (submit.textContent = on ? "Agendar download" : "Iniciar download"),
);
const editField = scheduleField("editField");
const timeDialog = $<HTMLDialogElement>("#timeDialog");
let editingId = 0;
$("#editTime").onclick = () => {
  editingId = selected.id;
  editField.reset(selected.private, selected.scheduled_at);
  $("#timeError").hidden = true;
  timeDialog.showModal();
};
$("#backTime").onclick = () => timeDialog.close();
$("#saveTime").onclick = () => {
  try {
    void changeTime(editingId, editField.value(), false);
  } catch (e) {
    showTimeError(e);
  }
};
function showTimeError(e: unknown) {
  $("#timeError").hidden = false;
  $("#timeError").textContent = String(e);
}
$("#unschedule").onclick = () => void changeTime(selected.id, null, false);
async function changeTime(
  id: number,
  scheduledAt: number | null,
  startNow: boolean,
) {
  try {
    await invoke("schedule_download", { id, scheduledAt, startNow });
    timeDialog.close();
    filter = "all";
    await sync();
    if (!scheduledAt && !startNow)
      notify("Agendamento cancelado. Download pausado.");
  } catch (e) {
    if (timeDialog.open) showTimeError(e);
    else notify(String(e));
  }
}

const powerDialog = $<HTMLDialogElement>("#powerDialog");
const banner = $("#countdown");
let armed = false,
  powerTimer = 0,
  powerRevision = 0;
interface PowerStatus {
  armed: boolean;
  remaining: number | null;
  finished: boolean;
  simulated: boolean;
}
async function power(enabled: boolean | null) {
  const revision = ++powerRevision;
  clearTimeout(powerTimer);
  try {
    const state = await invoke<PowerStatus>("session_power", {
      enabled,
      visible:
        !banner.hidden &&
        !document.hidden &&
        !document.querySelector("dialog[open]"),
    });
    if (revision !== powerRevision) return;
    if (state.finished)
      notify(
        state.simulated
          ? "Simulação concluída. Nenhum comando enviado ao Windows."
          : "Desligamento solicitado ao Windows.",
      );
    else if (armed && !state.armed) notify("Desligamento cancelado.");
    armed = state.armed;
    banner.hidden = state.remaining === null;
    $("#powerTime").textContent =
      (state.simulated ? "Simulação · " : "") +
      "O PC será desligado em " +
      state.remaining +
      " s";
    $("#power").setAttribute("aria-pressed", String(armed));
    $("#power span").textContent = armed
      ? state.simulated
        ? "Simulação ativa"
        : "Cancelar desligamento"
      : "Desligar ao concluir";
    if (armed) powerTimer = window.setTimeout(() => void power(null), 850);
  } catch (e) {
    if (revision !== powerRevision) return;
    notify(String(e));
    if (armed) powerTimer = window.setTimeout(() => void power(false), 1000);
  }
}
$("#power").onclick = () => {
  if (armed) void power(false);
  else powerDialog.showModal();
};
$("#backPower").onclick = () => powerDialog.close();
$("#armPower").onclick = () => {
  powerDialog.close();
  void power(true);
};
$("#stopPower").onclick = () => void power(false);
