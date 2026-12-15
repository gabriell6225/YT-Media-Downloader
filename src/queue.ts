export type State = "active" | "paused" | "done" | "error";
export interface Media {
  selection?: { video: string | null; audio: string | null };
  id: number;
  private: boolean;
  priority: boolean;
  first_progress_ms?: number | null;
  cache_hit?: boolean;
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
