import { invoke } from "@tauri-apps/api/core";

export async function enqueue<T>(
  command: "start_batch" | "start_download",
  args: Record<string, unknown>,
): Promise<T | null> {
  try {
    return await invoke<T>(command, args);
  } catch (e) {
    const match = /^DUPLICATE\|([0-9,]+)$/.exec(String(e));
    if (!match) throw e;
    const positions = match[1].split(",");
    const dialog = document.querySelector<HTMLDialogElement>("#duplicates")!;
    const batch = command === "start_batch";
    dialog.querySelector("h2")!.textContent = batch
      ? "Itens repetidos"
      : "Download repetido";
    dialog.querySelector("p")!.textContent =
      (batch
        ? "Posições na seleção com a mesma mídia, formato e qualidade — " +
          positions.slice(0, 10).join(", ") +
          (positions.length > 10 ? "…" : "") +
          ". "
        : "A mesma mídia, formato e qualidade já aparecem na fila ou na pasta. ") +
      "Os arquivos existentes serão preservados.";
    dialog.querySelector<HTMLButtonElement>("#skipDuplicates")!.hidden = !batch;
    dialog.returnValue = "cancel";
    const answer = await new Promise<string>((resolve) => {
      dialog.onclose = () => resolve(dialog.returnValue);
      dialog.showModal();
    });
    if (answer !== "skip" && answer !== "copy") return null;
    return invoke<T>(command, { ...args, conflict: answer });
  }
}
