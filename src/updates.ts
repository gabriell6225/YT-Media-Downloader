import { invoke, isTauri } from "@tauri-apps/api/core";

interface Installed {
  app: string;
  extractor: string;
  bundled: string;
  warning?: string;
  portable: boolean;
}
interface Offer {
  version: string;
  notes: string;
}
const el = (id: string) => document.getElementById(id)!;
const button = (id: string) => el(id) as HTMLButtonElement;

// Same Tauri package version used by Updates, About and copied diagnostics.
export let installedAppVersion: string | undefined;
export async function setupUpdates(
  auto: boolean,
  notify: (message: string) => void,
) {
  if (!isTauri()) {
    for (const id of ["checkApp", "checkYt"]) button(id).disabled = true;
    return;
  }
  let installed: Installed;
  let app: Offer | null = null,
    yt: string | null = null;
  let applying = false;
  const checking = new Set<string>();
  function status(product: string, text: string, state = "") {
    const node = el(product + "Status");
    node.textContent =
      product === "yt" && installed.warning
        ? installed.warning + " " + text
        : text;
    node.dataset.state = state;
  }
  function render() {
    el("appVersion").textContent =
      "Versão " +
      installed.app +
      (installed.portable ? " · Portátil" : " · Windows x64");
    el("ytVersion").textContent = "yt-dlp " + installed.extractor;
    el("resetYt").hidden = installed.extractor === installed.bundled;
    el("resetYt").textContent =
      "Restaurar versão incluída (" + installed.bundled + ")";
    el("installApp").textContent = installed.portable
      ? "Verificar assinatura"
      : "Instalar e reiniciar";
    el("changes").textContent = app?.notes || "";
    el("changes").hidden = !app?.notes;
    el("appActions").hidden = !app;
    el("ytActions").hidden = !yt;
    el("updatesTab").classList.toggle("pending", !!(yt || app));
    for (const b of document.querySelectorAll<HTMLButtonElement>(
      "#updates button",
    ))
      b.disabled = applying || !!checking.size;
  }
  async function check(product: "app" | "yt") {
    if (applying || checking.has(product)) return;
    checking.add(product);
    if (product === "app") app = null;
    else yt = null;
    render();
    status(
      product,
      product === "app"
        ? "Consultando o canal do aplicativo…"
        : "Consultando a versão oficial no GitHub…",
    );
    try {
      if (product === "app") {
        app = await invoke<Offer | null>("check_app");
        status(
          product,
          app
            ? "Versão " +
                app.version +
                " disponível." +
                (installed.portable
                  ? " A edição portátil requer substituição manual."
                  : " A instalação fechará o aplicativo.")
            : "Você já está na versão mais recente.",
          "success",
        );
      } else {
        yt = await invoke<string | null>("check_extractor");
        status(
          product,
          yt
            ? "Versão " +
                yt +
                " disponível. A troca aguarda o fim das tarefas em uso."
            : "Você já está na versão mais recente.",
          "success",
        );
      }
    } catch (e) {
      const message = String(e);
      status(
        product,
        message,
        message.startsWith("Canal ") ? "" : "error",
      );
    } finally {
      checking.delete(product);
      render();
    }
  }
  async function apply(product: "app" | "yt", target: string) {
    if (applying || checking.size) return;
    applying = true;
    render();
    try {
      if (product === "app") {
        status(product, "Validando a assinatura e a versão do pacote…");
        await invoke("apply_app", { target });
        app = null;
        status(
          product,
          "Assinatura e versão confirmadas. Mantenha a pasta Data ao substituir a versão portátil.",
          "success",
        );
      } else {
        status(
          product,
          target === installed.bundled
            ? "Restaurando a versão incluída…"
            : "Baixando e testando o pacote. Se houver tarefas em uso, a troca aguardará até dois minutos.",
        );
        installed.extractor = await invoke<string>("apply_extractor", {
          target,
        });
        installed.warning = undefined;
        yt = null;
        status(
          product,
          "yt-dlp " +
            installed.extractor +
            " ativo. Não é necessário reiniciar.",
          "success",
        );
      }
    } catch (e) {
      status(product, String(e), "error");
    } finally {
      applying = false;
      render();
    }
  }
  try {
    installed = await invoke<Installed>("installed");
    installedAppVersion = installed.app;
    el("aboutVersion").textContent = "Versão " + installed.app;
  } catch {
    notify("Falha ao consultar as versões instaladas.");
    return;
  }
  status("app", "Verifique a versão e as novidades antes de instalar.");
  status(
    "yt",
    "Atualize o extrator sem reinstalar o aplicativo.",
    installed.warning ? "error" : "",
  );
  button("checkApp").onclick = () => check("app");
  button("checkYt").onclick = () => check("yt");
  button("laterApp").onclick = () => {
    app = null;
    status("app", "Atualização adiada. Verifique novamente quando quiser.");
    render();
  };
  button("laterYt").onclick = () => {
    yt = null;
    status("yt", "Atualização adiada. Verifique novamente quando quiser.");
    render();
  };
  button("installApp").onclick = () => {
    if (app) void apply("app", app.version);
  };
  button("installYt").onclick = () => {
    if (yt) void apply("yt", yt);
  };
  button("resetYt").onclick = () => apply("yt", installed.bundled);
  render();
  if (installed.warning) notify(installed.warning);
  if (auto) {
    await Promise.all([check("app"), check("yt")]);
    if (!installed.warning && (app || yt))
      notify("Há atualizações disponíveis em Configurações → Atualizações.");
  }
}
