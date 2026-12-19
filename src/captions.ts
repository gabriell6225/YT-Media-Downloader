import { selection } from "./features";
export type Language = { name: string; code: string; automatic: boolean };
const list = document.getElementById("captionList")!;
const box = document.getElementById("captionBox") as HTMLDetailsElement;
const filter = document.getElementById("captionFilter") as HTMLInputElement;
filter.oninput = () => {
  for (const label of list.querySelectorAll("label"))
    label.hidden = !label.textContent
      ?.toLowerCase()
      .includes(filter.value.toLowerCase().trim());
};
function summary() {
  const n = list.querySelectorAll("input:checked").length;
  box.querySelector("summary")!.textContent = n
    ? "Legendas · " + n + (n === 1 ? " selecionada" : " selecionadas")
    : "Legendas · Opcional";
}
export function languages(entries: Language[] = []) {
  box.hidden = true;
  box.open = false;
  filter.value = "";
  list.replaceChildren(
    ...entries.map((e) => {
      const label = document.createElement("label");
      label.className = "check";
      const input = document.createElement("input");
      input.type = "checkbox";
      input.value = e.code;
      input.dataset.source = e.automatic ? "auto" : "manual";
      input.onchange = () => {
        for (const other of list.querySelectorAll<HTMLInputElement>(
          "input:checked",
        ))
          if (other !== input && other.value === input.value)
            other.checked = false;
        summary();
      };
      label.append(
        input,
        document.createTextNode(
          (e.automatic ? "Automática" : "Manual") +
            " · " +
            e.name +
            " (" +
            e.code +
            ")",
        ),
      );
      return label;
    }),
  );
  summary();
}
export function showCaptions(sound: boolean) {
  box.hidden = sound || !list.childElementCount;
}
export function captions() {
  if (box.hidden) return;
  const values = (source: string) =>
    [
      ...list.querySelectorAll<HTMLInputElement>(
        'input[data-source="' + source + '"]:checked',
      ),
    ]
      .map((i) => i.value)
      .join(",");
  return selection(
    (document.getElementById("captionFormat") as HTMLSelectElement).value,
    values("manual"),
    values("auto"),
  );
}
