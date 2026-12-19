import type { Media } from "./queue";

// Only numeric metrics and fixed labels are allowed on the clipboard.
export function diagnostics(m: Media, appVersion?: string): string {
  const t = m.timing;
  if (m.private || !t) return "";
  const lines = [`YT-Media-Downloader ${appVersion ? "v" + appVersion : "(versão indisponível)"} · Desempenho`];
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
  if (t.lookup) {
    const names = {
      preview: "Prévia individual",
      review: "Seleção do lote",
      sequence: "Sequência da fila",
      priority: "Prioridade",
      interest: "Interação na fila",
    };
    if (Object.hasOwn(names, t.lookup.origin))
      lines.push("Origem da análise · " + names[t.lookup.origin]);
  }
  if (t.before_priority != null)
    lines.push(
      t.before_priority
        ? "Análise pronta antes da prioridade"
        : "Análise concluída após a prioridade",
    );
  ms("Duração da consulta separada", t.lookup_ms);
  ms("Consulta · abertura do processo", t.lookup?.spawn_ms);
  ms("Consulta · execução até a saída", t.lookup?.response_ms);
  ms("Consulta · leitura do JSON", t.lookup?.parse_ms);
  ms("Idade da análise ao iniciar", t.cache_age_ms);
  if (t.dispatch_ms != null)
    lines.push(
      "Metadados · " + (t.metadata_enabled ? "Ativados" : "Desativados"),
    );
  ms("Da vaga até iniciar a tarefa", t.dispatch_ms);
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
  ms("Espera informada pela fonte", t.site_wait_ms);
  if (t.internal_retries && Number.isInteger(t.internal_retries))
    lines.push("Novas extrações detectadas · " + t.internal_retries);
  const n = t.transport;
  if (n) {
    lines.push("Primeiro túnel de mídia após os formatos");
    ms("Dos formatos ao pedido de conexão", n.connect_after_ms);
    ms("Resolução DNS", n.dns_ms);
    ms("Conexão TCP", n.tcp_ms);
    if (Number.isInteger(n.attempts))
      lines.push("Tentativas TCP · " + n.attempts);
    ms("Dos formatos à resposta criptografada", n.encrypted_after_ms);
    ms("Espera por banda no túnel", n.throttled_ms);
    if (Number.isInteger(n.connections))
      lines.push("Pedidos de túnel até o progresso · " + n.connections);
  } else if (t.dispatch_ms != null && m.first_progress_ms != null)
    lines.push("Sem novo túnel de mídia observado após os formatos");
  return lines.join("\n");
}
