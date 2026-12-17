export function copiedLink(value: string) {
  const raw = value.trim();
  if (raw.length > 4096 || /\s/.test(raw) || !/^https?:\/\//i.test(raw))
    return "";
  try {
    const url = new URL(raw);
    const host = url.hostname;
    if (
      url.username ||
      url.password ||
      url.port ||
      ![
        "youtu.be",
        "youtube.com",
        "www.youtube.com",
        "music.youtube.com",
        "m.youtube.com",
      ].includes(host)
    )
      return "";
    const prefix =
      host === "music.youtube.com"
        ? "https://music.youtube.com"
        : "https://www.youtube.com";
    const path = url.pathname.replace(/\/+$/, "");
    if (host !== "youtu.be" && path === "/playlist") {
      const list = url.searchParams.get("list") || "";
      return /^[\w-]{1,128}$/.test(list)
        ? prefix + "/playlist?list=" + list
        : "";
    }
    const id =
      host === "youtu.be"
        ? path.slice(1)
        : path === "/watch"
          ? url.searchParams.get("v")
          : path.match(/^\/(?:shorts|live|embed)\/([\w-]+)$/)?.[1];
    return id && /^[\w-]{11}$/.test(id) ? prefix + "/watch?v=" + id : "";
  } catch {
    return "";
  }
}
export interface Outcome {
  at: number;
  bytes: number;
  done: boolean;
}
export function totals(items: Outcome[], days: number, now = new Date()) {
  const date = new Date(now);
  date.setHours(0, 0, 0, 0);
  date.setDate(date.getDate() - days + 1);
  const range = items.filter((item) => !days || item.at >= date.getTime());
  const done = range.filter((item) => item.done);
  return {
    items: range.length,
    done: done.length,
    errors: range.length - done.length,
    bytes: done.reduce((sum, item) => sum + item.bytes, 0),
  };
}
export type Captions = {
  format: string;
  manual: string[];
  automatic: string[];
};
export function selection(
  format: string,
  manual: string,
  automatic: string,
): Captions | undefined {
  const parse = (s: string) =>
    s
      .trim()
      .split(/[,\s]+/)
      .filter(Boolean);
  const result = { format, manual: parse(manual), automatic: parse(automatic) };
  const codes = [...result.manual, ...result.automatic];
  if (!codes.length) return;
  if (
    codes.length > 8 ||
    new Set(codes).size !== codes.length ||
    codes.some(
      (c) => !/^[a-z][\w-]{0,31}$/i.test(c) || ["all", "live_chat"].includes(c),
    )
  )
    throw new Error(
      "Use até oito códigos de idioma diferentes, como pt-BR e en.",
    );
  return result;
}

// Tauri Clipboard Manager serializes arboard's ContentNotAvailable as text.
export function emptyClipboard(error: unknown) {
  return String(error).includes(
    "clipboard contents were not available in the requested format or the clipboard is empty",
  );
}
