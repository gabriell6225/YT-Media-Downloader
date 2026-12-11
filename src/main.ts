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
  Download,
  CirclePause,
  type IconNode,
} from "lucide";
import { isTauri, invoke } from "@tauri-apps/api/core";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { downloadDir } from "@tauri-apps/api/path";
import { openPath } from "@tauri-apps/plugin-opener";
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
  Trash2,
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
async function openDownloads() {
  if (!isTauri())
    return notify("Abra o aplicativo desktop para acessar a pasta Downloads.");
  try {
    await openPath(await downloadDir());
  } catch {
    notify("Não foi possível abrir a pasta Downloads.");
  }
}
$("#folder").onclick = openDownloads;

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
  const mediaIcon = m.format === "MP3" ? Music2 : Video;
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
    if (m.state === "done") return openDownloads();
    void control(m.state === "active" ? "pause" : "resume", m.id);
  } else {
    const close = selected === m && !menu.hidden;
    selected = m;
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
    m.file,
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
function qualities() {
  const values =
    format.value === "MP3"
      ? ["320 kbps", "192 kbps", "128 kbps"]
      : ["4K", "1440p", "1080p", "720p", "480p"];
  quality.replaceChildren(...values.map((v) => new Option(v, v)));
  if (values.includes(preferences.quality)) quality.value = preferences.quality;
}
format.onchange = qualities;
function showOptions(settings: boolean) {
  $("h2").textContent = settings ? "Configurações" : "Novo download";
  $("#submit").textContent = settings
    ? "Salvar preferências"
    : "Iniciar download";
  $("#source").hidden = link.disabled = settings;

  link.value = url.value.trim();
  link.setCustomValidity("");

  format.value = preferences.format;
  qualities();
  options.showModal();
  if (!settings) link.focus();
}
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
link.oninput = () => link.setCustomValidity("");
$("#options").onsubmit = async (e) => {
  e.preventDefault();
  const request = { format: format.value, quality: quality.value };
  if (link.disabled) {
    Object.assign(preferences, request);
    localStorage.setItem("preferences", JSON.stringify(preferences));
    notify("Preferências salvas");
  } else {
    if (!isTauri())
      return notify("Abra o aplicativo do Windows para iniciar o download.");
    const submit = $<HTMLButtonElement>("#submit");
    submit.disabled = true;
    try {
      await invoke("start_download", {
        request: { ...request, url: link.value.trim() },
      });
    } catch (e) {
      link.setCustomValidity(String(e));
      link.reportValidity();
      return;
    } finally {
      submit.disabled = false;
    }
    url.value = "";
    filter = "all";
    search(false);
    $("main").scrollTop = 0;
    await sync();
  }
  options.close();
};
format.addEventListener("change", () => link.setCustomValidity(""));
quality.addEventListener("change", () => link.setCustomValidity(""));
render();
if (isTauri()) void sync();
