export interface Clip {
  start: number;
  end: number;
  precise: boolean;
}

export function clock(s: number) {
  return [Math.floor(s / 3600), Math.floor(s / 60) % 60, s % 60]
    .map((n) => String(n).padStart(2, "0"))
    .join(":");
}

export function seconds(text: string) {
  const raw = text.trim();
  if (!/^(?:\d{1,3}:)?[0-5]?\d:[0-5]\d$/.test(raw)) return NaN;
  return raw.split(":").reduce((total, n) => total * 60 + Number(n), 0);
}

export function interval(
  a: string,
  b: string,
  total: number,
  precise: boolean,
): Clip {
  const start = seconds(a),
    end = seconds(b);
  if (!Number.isFinite(start + end)) throw Error("Use MM:SS ou HH:MM:SS.");
  if (start >= end) throw Error("O fim precisa ser posterior ao início.");
  if (!Number.isFinite(total) || end > total)
    throw Error("O trecho ultrapassa a duração da mídia.");
  return { start, end, precise };
}

export function setupClip() {
  const el = (id: string) => document.getElementById(id)!;
  const input = (id: string) => el(id) as HTMLInputElement;
  const enabled = input("clipOn"),
    box = el("clipPanel"),
    first = input("clipStart"),
    last = input("clipEnd");
  const left = input("clipLeft"),
    right = input("clipRight"),
    bar = el("clipBar"),
    length = el("clipLength");
  const mode = document.getElementById("clipMode") as HTMLSelectElement;
  let total = 0;
  function read() {
    return interval(first.value, last.value, total, mode.value === "precise");
  }
  function refresh() {
    box.hidden = !enabled.checked;
    el("clipHelp").textContent =
      mode.value === "precise"
        ? "Recodifica para aproximar o corte do instante escolhido. Pode mudar o codec e a qualidade."
        : "Copia os fluxos no corte. O vídeo pode começar no quadro-chave anterior e a duração pode variar.";
    try {
      const { start, end } = read();
      left.value = String(start);
      right.value = String(end);
      left.setAttribute("aria-valuetext", clock(start));
      right.setAttribute("aria-valuetext", clock(end));
      bar.style.setProperty("--from", (start / total) * 100 + "%");
      bar.style.setProperty("--to", (end / total) * 100 + "%");
      left.style.zIndex = start / total > 0.95 ? "2" : "";
      length.textContent = "Duração · " + clock(end - start);
      length.classList.remove("invalid");
    } catch (e) {
      length.textContent = (e as Error).message;
      length.classList.add("invalid");
    }
  }
  first.oninput = last.oninput = mode.onchange = enabled.onchange = refresh;
  left.oninput = () => {
    first.value = clock(Math.min(+left.value, +right.value - 1));
    last.value = clock(+right.value);
    refresh();
  };
  right.oninput = () => {
    last.value = clock(Math.max(+right.value, +left.value + 1));
    first.value = clock(+left.value);
    refresh();
  };
  return {
    reset(duration = "") {
      total = seconds(duration);
      enabled.checked = false;
      el("clipBox").hidden = !(total > 0);
      box.hidden = true;
      if (!(total > 0)) return;
      left.max = right.max = String(total);
      first.value = clock(0);
      last.value = clock(total);
      mode.value = "precise";
      refresh();
    },
    format(format: string) {
      const original = format.startsWith("Original");
      mode.disabled = original;
      if (original) mode.value = "fast";
      el("clipOriginal").hidden = !original;
      refresh();
    },
    value: () => (enabled.checked ? read() : undefined),
  };
}
