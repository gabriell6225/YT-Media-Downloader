export type State = "active" | "paused" | "done" | "error";
export interface Media {
  selection?: { video: string | null; audio: string | null };
  id: number;
  private: boolean;
  priority: boolean;
  first_progress_ms?: number | null;
  cache_hit?: boolean;
  transferring?: boolean;
  timing?: {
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
