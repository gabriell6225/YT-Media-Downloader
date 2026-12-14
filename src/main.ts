import "@fontsource-variable/inter";
import "./style.css";
import {
  createElement,
  Settings,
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
  Settings,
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
const icon = (node: IconNode) =>
  createElement(node, { "aria-hidden": "true" }).outerHTML;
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

const preferences = JSON.parse(
  localStorage.getItem("preferences") || '{"format":"MP4","quality":"1080p"}',
);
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

function metrics(m: Media) {
  if (m.state === "error")
    return `<div class="metrics failed"><b>Falha</b><span>${escapeText(m.error || "Verifique os detalhes.")}</span></div>`;
  if (m.state === "done")
    return `<div class="metrics"><b>${icon(CircleCheck)}Concluído</b><span class="dot"></span>${m.completed > 1 ? m.completed + " arquivos" : size(m.mb)}</div>`;
  const paused = m.state === "paused";
  const loading = !paused && m.phase !== "Baixando";
  const detail = paused
    ? icon(CirclePause) + "Pausado"
    : loading
      ? m.phase
      : icon(ArrowDown) + decimal(m.speed) + " MB/s";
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
            m.state === "error" ? "Tentar novamente" : "Retomar",
            Play,
          ] as const)
        : (["Abrir pasta", FolderOpen] as const);
  return `<article class="${m.state}" data-id="${m.id}">
    <div class="thumb">${m.thumbnail ? `<img src="${escapeText(m.thumbnail)}" referrerpolicy="no-referrer" alt=""><small>${escapeText(m.duration || "")}</small>` : icon(mediaIcon)}</div>
    <div class="content">
      <h3 title="${escapeText(m.title)}">${escapeText(m.title)}</h3>
      <div class="meta"><span>${escapeText(m.channel)}</span><span class="dot"></span>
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
function render() {
  $("nav").innerHTML = (Object.keys(states) as Filter[])
    .filter(
      (key) =>
        key !== "error" ||
        filter === "error" ||
        queue.some((m) => m.state === "error"),
    )
    .map(
      (key) =>
        `<button data-filter="${key}" aria-pressed="${filter === key}">${states[key]}<span>${queue.filter((m) => key === "all" || m.state === key).length}</span></button>`,
    )
    .join("");
  const active = queue.filter((m) => m.state === "active");
  pauseAll.disabled = !queue.some(
    (m) => m.state === "active" || m.state === "paused",
  );
  pauseAll.innerHTML =
    active.length || pauseAll.disabled
      ? icon(Pause) + "Pausar todos"
      : icon(Play) + "Retomar todos";
  const visible = queue.filter(
    (m) =>
      (filter === "all" || m.state === filter) &&
      [m.title, m.channel, m.format, m.quality, m.url]
        .join(" ")
        .toLowerCase()
        .includes(query.value.trim().toLowerCase()),
  );
  list.innerHTML =
    visible.map(row).join("") ||
    `<div class="empty">${icon(query.value ? Search : Download)}${query.value ? "Nenhum resultado encontrado" : queue.length ? "Nenhum download nesta lista" : "Cole um link para começar"}</div>`;
  const count = active.length;
  $("#status").innerHTML =
    `<span class="light ${count ? "on" : ""}"></span>${count === 1 ? "1 download ativo" : count + " downloads ativos"}<span class="divider"></span>${icon(ArrowDown)}${decimal(active.reduce((sum, m) => sum + m.speed, 0))} MB/s`;
}
let revision = 0;
async function refresh() {
  const version = ++revision;
  const next = await invoke<Media[]>("list_downloads");
  if (version !== revision || JSON.stringify(next) === JSON.stringify(queue))
    return;
  queue = next;
  if (selected) selected = queue.find((m) => m.id === selected.id) ?? selected;
  render();
}
let pending: number | undefined;
async function sync() {
  window.clearTimeout(pending);
  try {
    await refresh();
  } catch (err) {
    notify(String(err));
  }
  window.clearTimeout(pending);
  if (queue.some((m) => m.state === "active"))
    pending = window.setTimeout(sync, 500);
}
async function control(
  action: "pause" | "resume" | "remove",
  id: number | null,
) {
  try {
    await invoke("control_download", { id, action });
    await sync();
  } catch (e) {
    notify(String(e));
  }
}

$("nav").onclick = (e) => {
  const button = (e.target as Element).closest("button");
  if (button) {
    filter = button.dataset.filter as Filter;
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
list.onclick = (e) => {
  const btn = (e.target as Element).closest("button");
  if (!btn) return;
  const m = queue.find(
    (item) => item.id === Number(btn.closest("article")!.dataset.id),
  )!;
  if (btn.classList.contains("action")) {
    if (m.state === "done") return openDownloads(m.id);
    void control(m.state === "active" ? "pause" : "resume", m.id);
  } else {
    const close = selected === m && !menu.hidden;
    selected = m;
    $("#recycle").hidden = m.state !== "done";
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
$("main").onscroll = () => (menu.hidden = true);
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
$("#details").onclick = () => {
  const m = selected;
  $("#description").textContent = [
    m.title,
    m.url || m.channel,
    m.format + " • " + m.quality + " • " + size(m.mb),
    states[m.state] + " (" + Math.floor(m.percent) + "%)",
    m.error,
    m.limit ? m.limit + " KiB/s" : "Sem limite de velocidade",
    m.file || m.destination,
    m.completed > 1 ? m.completed + " arquivos" : null,
  ]
    .filter(Boolean)
    .join("\n");
  info.showModal();
};

const url = input("#url"),
  link = input("#link");
const options = $<HTMLDialogElement>("dialog");
const format = $<HTMLSelectElement>("#format"),
  quality = $<HTMLSelectElement>("#quality");
const submit = $<HTMLButtonElement>("#submit"),
  limit = input("#limit");
const audio = ["MP3", "Opus", "AAC", "OGG Vorbis"];
interface Preview {
  title: string;
  channel: string;
  duration: string;
  thumbnail: string | null;
  playlist: boolean;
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
  const heights = format.value === "MP4" ? preview?.mp4 : preview?.webm;
  const values = sound
    ? ["320 kbps", "256 kbps", "192 kbps", "128 kbps"]
    : preview && !preview.playlist
      ? heights!.map((h) => (h === 2160 ? "4K" : h + "p"))
      : ["4K", "1440p", "1080p", "720p", "480p", "360p"];
  quality.replaceChildren(...values.map((v) => new Option(v, v)));
  if (values.includes(preferences.quality)) quality.value = preferences.quality;
  else if (sound) quality.value = "192 kbps";
  $("#qualityLabel span").textContent = sound
    ? "Taxa de bits"
    : preview && !preview.playlist
      ? "Resolução"
      : "Resolução máxima";
  $("#hint").textContent = link.disabled
    ? "A pasta e o limite valerão para novos downloads. Deixe o limite em branco para usar toda a banda disponível."
    : (music ? "YouTube Music • Somente áudio. " : "") +
      (preview?.playlist ? "A playlist inteira será baixada. " : "") +
      (sound
        ? format.value === "AAC"
          ? "Áudio AAC em arquivo .m4a."
          : format.value === "OGG Vorbis"
            ? "Áudio Vorbis em arquivo .ogg."
            : "A qualidade final depende do áudio original."
        : "");
  $("#hint").hidden = !$("#hint").textContent;
}
function formats() {
  const values = [...audio];
  if (!isMusic()) {
    if (!preview || preview.playlist || preview.webm.length)
      values.unshift("WEBM");
    if (!preview || preview.playlist || preview.mp4.length)
      values.unshift("MP4");
  }
  const chosen = format.value || preferences.format;
  format.replaceChildren(
    ...values.map((v) => new Option(v === "WEBM" ? "WebM" : v, v)),
  );
  if (values.includes(chosen)) format.value = chosen;
  else if (values.includes(preferences.format))
    format.value = preferences.format;
  qualities();
}
format.onchange = qualities;
const photo = $<HTMLImageElement>("#photo");
photo.onerror = () => (photo.hidden = true);
function analyze() {
  const generation = ++analysis;
  clearTimeout(debounce);
  problem();
  preview = undefined;
  photo.hidden = true;
  photo.removeAttribute("src");
  $("#duration").textContent = "";
  $("#retry").hidden = true;
  const value = link.value.trim();
  const settings = link.disabled;
  $("#preview").hidden = settings;
  $("#mediaTitle").textContent = value
    ? "Consultando o YouTube…"
    : "Prévia da mídia";
  $("#author").textContent = value
    ? "Buscando miniatura e formatos disponíveis"
    : "Cole um link para ver as opções disponíveis.";
  $("#cover").classList.toggle("loading", !!value && !settings);
  submit.disabled = false;
  formats();
  if (settings || !value) return;
  submit.disabled = true;
  debounce = window.setTimeout(async () => {
    try {
      if (!isTauri())
        throw new Error("Abra a versão para Windows para consultar o YouTube.");
      const data = await invoke<Preview>("analyze_link", { url: value });
      if (generation !== analysis) return;
      preview = data;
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
  }, 350);
}
$("#retry").onclick = analyze;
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
function showOptions(settings: boolean) {
  $("h2").textContent = settings ? "Configurações" : "Novo download";
  submit.textContent = settings ? "Salvar preferências" : "Iniciar download";
  link.disabled = $("#source").hidden = settings;
  link.value = settings ? "" : url.value.trim();
  format.replaceChildren();
  limit.value = preferences.limit ? String(preferences.limit) : "";
  picked = false;
  setFolder("Downloads");
  if (isTauri())
    invoke<string>("get_folder")
      .then((dir) => {
        if (!picked) setFolder(dir);
      })
      .catch((e) => problem(String(e)));
  options.showModal();
  analyze();
  if (!settings) link.focus();
}
options.onclose = () => {
  analysis++;
  clearTimeout(debounce);
  if (isTauri()) void invoke("cancel_analysis");
};
$("#paste").onclick = async () => {
  url.focus();
  try {
    const value = await navigator.clipboard.readText();
    if (value.trim()) url.value = value.trim();
    else notify("Área de transferência vazia.");
  } catch {
    notify("Use Ctrl+V ou ⌘V para colar o link.");
  }
};
$("#settings").onclick = () => showOptions(true);
$("#add").onsubmit = (e) => {
  e.preventDefault();
  showOptions(false);
};
$("#cancel").onclick = () => options.close();
link.oninput = analyze;
$("#options").onsubmit = async (e) => {
  e.preventDefault();
  if (submit.disabled) return;
  const request = {
    format: format.value,
    quality: quality.value,
    limit: Number(limit.value || 0),
  };
  submit.disabled = true;
  try {
    if (link.disabled) {
      if (picked) await invoke("save_folder");
      Object.assign(preferences, request);
      localStorage.setItem("preferences", JSON.stringify(preferences));
      notify("Preferências salvas");
    } else {
      if (!isTauri()) throw new Error("Use o aplicativo para Windows.");
      await invoke("start_download", {
        request: { ...request, url: link.value.trim() },
        usePicked: picked,
      });
      url.value = "";
      filter = "all";
      search(false);
      $("main").scrollTop = 0;
      await sync();
    }
    options.close();
  } catch (error) {
    problem(String(error));
  } finally {
    submit.disabled = false;
  }
};
render();
if (isTauri()) void sync();
