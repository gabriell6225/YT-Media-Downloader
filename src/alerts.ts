import type { Media } from "./queue";

export function alertTracker() {
  let previous: Map<number, string> | undefined;
  const pending = new Set<number>();
  return (rows: Media[]) => {
    const groups = new Map<number, Media[]>();
    const states = new Map<number, string>();
    for (const m of rows) {
      if (m.private) continue;
      const key = m.batch_id || m.id;
      const list = groups.get(key) ?? [];
      list.push(m);
      groups.set(key, list);
      states.set(m.id, m.state);
      if (
        previous &&
        previous.get(m.id) !== m.state &&
        (m.state === "done" || m.state === "error")
      )
        pending.add(key);
    }
    previous = states;
    const messages: string[] = [];
    for (const key of pending) {
      const list = groups.get(key) ?? [];
      if (
        list.some(
          (m) =>
            m.state === "active" ||
            m.state === "paused" ||
            m.state === "scheduled",
        )
      )
        continue;
      pending.delete(key);
      if (!list.length) continue;
      const failed = list.filter((m) => m.state === "error").length;
      messages.push(
        list.length === 1
          ? failed
            ? "Falha no download. Confira os detalhes na fila."
            : "Download concluído."
          : `Lote finalizado · ${list.length - failed} concluído(s) · ${failed} falha(s)`,
      );
    }
    return messages;
  };
}
