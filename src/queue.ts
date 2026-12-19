export type State = "scheduled" | "active" | "paused" | "done" | "error";
export interface Media {
  clip?: import("./clip").Clip;
  audio_warning?: string;
  caption_warning?: string;
  files?: string[];
  selection?: { video: string | null; audio: string | null };
  batch_id?: number;
  id: number;
  private: boolean;
  priority: boolean;
  first_progress_ms?: number | null;
  cache_hit?: boolean;
  transferring?: boolean;
  timing?: {
    metadata_enabled?: boolean;
    dispatch_ms?: number | null;
    lookup?: {
      origin: "preview" | "review" | "sequence" | "priority" | "interest";
      spawn_ms: number | null;
      response_ms: number | null;
      parse_ms: number | null;
    } | null;
    before_priority?: boolean | null;
    transport?: {
      connections: number;
      attempts: number;
      connect_after_ms: number;
      dns_ms: number | null;
      tcp_ms: number | null;
      encrypted_after_ms: number | null;
      throttled_ms: number;
    } | null;
    site_wait_ms?: number | null;
    internal_retries?: number;
    lookup_ms: number | null;
    cache_age_ms: number | null;
    ready_ms: number | null;
    waiting_ms: number | null;
    slot_ms: number | null;
    spawn_ms: number | null;
    metadata_ms: number | null;
    priority_progress_ms: number | null;
    retry: boolean;
    parallel: number;
    bytes_per_second: number;
  } | null;
  metadata: boolean;
  destination: string;
  title: string;
  channel: string;
  format: string;
  quality: string;
  thumbnail: string | null;
  duration: string | null;
  url: string;
  mb: number;
  received: number;
  speed: number;
  percent: number;
  scheduled_at?: number | null;
  state: State;
  phase: string;
  file: string | null;
  error: string | null;
  eta: number | null;
  completed: number;
}
export const states = {
  all: "Todos",
  active: "Em andamento",
  scheduled: "Agendados",
  paused: "Pausados",
  done: "Concluídos",
  error: "Falhas",
};
export type Filter = keyof typeof states;
export const decimal = (num: number) =>
  num.toLocaleString("pt-BR", { maximumFractionDigits: 1 });
export const size = (mb: number) =>
  mb >= 1000
    ? (mb / 1000).toFixed(2).replace(".", ",") + " GB"
    : decimal(mb) + " MB";
export function eta(seconds: number) {
  return (
    (seconds >= 60 ? Math.floor(seconds / 60) + " min " : "") +
    (seconds % 60) +
    " s"
  );
}
