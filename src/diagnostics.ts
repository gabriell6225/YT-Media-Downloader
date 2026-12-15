import type { Media } from "./queue";

// Only numeric metrics and fixed labels are allowed on the clipboard.
export function diagnostics(m: Media): string {
  const t = m.timing;
  if (m.private || !t) return "";
  const lines = ["YT-Media-Downloader v0.7.0 · Desempenho"];
  const ms = (label: string, value?: number | null) => {
    if (typeof value === "number" && Number.isFinite(value))
      lines.push(label + " · " + value + " ms");
  };
  if (t.parallel > 0) {
    lines.push("Simultâneos · " + t.parallel);
    lines.push(
      "Limite inicial · " +
        (t.bytes_per_second
          ? t.bytes_per_second / 125000 + " Mbps"
          : "Sem limite"),
    );
  }
  if (t.slot_ms != null || t.waiting_ms != null) {
    ms("Prioridade até agora", t.waiting_ms);
    ms("Prioridade até análise pronta", t.ready_ms);
    ms("Prioridade até a vaga", t.slot_ms);
    ms("Prioridade até primeiro progresso", t.priority_progress_ms);
  }
  if (t.spawn_ms != null || t.cache_age_ms != null)
    lines.push(
      t.retry
        ? "Análise renovada após falha"
        : m.cache_hit
          ? "Análise reutilizada"
          : "Análise no download",
    );
  ms("Duração da consulta separada", t.lookup_ms);
  ms("Idade da análise ao iniciar", t.cache_age_ms);
  ms("Da vaga até abrir o processo", t.spawn_ms);
  ms("Da vaga até obter os formatos", t.metadata_ms);
  ms("Da vaga até primeiro progresso", m.first_progress_ms);
  if (
    t.metadata_ms != null &&
    m.first_progress_ms != null &&
    m.first_progress_ms >= t.metadata_ms
  )
    ms(
      "Dos formatos ao primeiro progresso",
      m.first_progress_ms - t.metadata_ms,
    );
  return lines.join("\n");
}
