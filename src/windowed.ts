import type { Media } from "./queue";

// Only mount nearby cards in large queues. Keep the original elements when
// playback progress changes so thumbnails and focused controls survive polling.
export function queueView(
  list: HTMLElement,
  viewport: HTMLElement,
  row: (m: Media) => string,
  metrics: (m: Media) => string,
) {
  const mounted = new Map<number, { node: HTMLElement; model: Media }>();
  let items: Media[] = [];
  let range = "";
  let frame = 0;
  function paint(force = false) {
    frame = 0;
    if (!items.length) return;
    const virtual = items.length > 40;
    list.classList.toggle("windowed", virtual);
    let first = 0,
      end = items.length,
      stride = 0;
    if (virtual) {
      const style = getComputedStyle(list);
      stride =
        parseFloat(style.getPropertyValue("--card-height")) +
        parseFloat(style.rowGap);
      const offset =
        viewport.getBoundingClientRect().top - list.getBoundingClientRect().top;
      first = Math.max(
        0,
        Math.min(items.length - 1, Math.floor(offset / stride) - 4),
      );
      end = Math.min(
        items.length,
        Math.max(
          first + 1,
          Math.ceil((offset + viewport.clientHeight) / stride) + 4,
        ),
      );
    }
    const key = [first, end, stride].join("/");
    if (!force && key === range) return;
    range = key;
    const windowRows = items.slice(first, end);
    const ids = new Set(windowRows.map((m) => m.id));
    for (const [id, card] of mounted) {
      if (!ids.has(id)) {
        card.node.remove();
        mounted.delete(id);
      }
    }
    list.style.paddingTop = first * stride + "px";
    list.style.paddingBottom = (items.length - end) * stride + "px";
    let cursor = list.firstElementChild;
    for (const m of windowRows) {
      let card = mounted.get(m.id);
      const prev = card?.model;
      if (
        !card ||
        !prev ||
        prev.state !== m.state ||
        prev.scheduled_at !== m.scheduled_at ||
        prev.priority !== m.priority ||
        prev.channel !== m.channel ||
        prev.title !== m.title ||
        prev.thumbnail !== m.thumbnail ||
        prev.duration !== m.duration ||
        prev.format !== m.format ||
        prev.quality !== m.quality ||
        prev.private !== m.private
      ) {
        const template = document.createElement("template");
        template.innerHTML = row(m);
        const node = template.content.firstElementChild as HTMLElement;
        if (card) {
          if (card.node === cursor) cursor = card.node.nextElementSibling;
          card.node.remove();
        }
        card = { node, model: m };
        mounted.set(m.id, card);
      } else if (prev !== m) {
        if (
          prev.speed !== m.speed ||
          prev.percent !== m.percent ||
          prev.received !== m.received ||
          prev.mb !== m.mb ||
          prev.eta !== m.eta ||
          prev.phase !== m.phase ||
          prev.error !== m.error ||
          prev.completed !== m.completed
        ) {
          card.node.querySelector(".progress")!.innerHTML = metrics(m);
        }
        card.model = m;
      }
      if (card.node !== cursor) list.insertBefore(card.node, cursor);
      cursor = card.node.nextElementSibling;
    }
  }
  function scroll() {
    if (items.length > 40 && !frame)
      frame = requestAnimationFrame(() => paint());
  }
  viewport.addEventListener("scroll", scroll, { passive: true });
  new ResizeObserver(scroll).observe(viewport);
  new ResizeObserver(scroll).observe(list);
  return (next: Media[], empty: string) => {
    items = next;
    if (!items.length) {
      mounted.clear();
      list.classList.remove("windowed");
      list.style.paddingTop = list.style.paddingBottom = "";
      list.innerHTML = empty;
      return;
    }
    if (!mounted.size) list.replaceChildren();
    paint(true);
  };
}
