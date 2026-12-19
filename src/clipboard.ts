import { readText } from "@tauri-apps/plugin-clipboard-manager";
import { copiedLink, emptyClipboard } from "./features";

const review = document.getElementById("reviewLink")!;
const box = document.getElementById("clipboardSuggestion")!;
let generation = 0,
  timer = 0;
export function watch(enabled: boolean, open: (link: string) => void) {
  const token = ++generation;
  clearTimeout(timer);
  review.onclick = null;
  box.hidden = true;
  if (!enabled) return;
  const seen = new Set<string>();
  let first = true;
  async function poll() {
    try {
      const link = copiedLink(await readText());
      if (token !== generation) return;
      if (link && !seen.has(link)) {
        if (seen.size >= 100) seen.delete(seen.values().next().value!);
        seen.add(link);
        if (!first) {
          box.hidden = false;
          review.onclick = () => {
            dismiss();
            open(link);
          };
        }
      }
      first = false;
    } catch (error) {
      // An empty clipboard is a valid baseline. If busy, retry the initial
      // read so a link copied during private mode cannot surface on resume.
      if (emptyClipboard(error)) first = false;
    }
    if (token === generation) timer = window.setTimeout(poll, 1100);
  }
  void poll();
}
function dismiss() {
  box.hidden = true;
  review.onclick = null;
}
document.getElementById("dismissLink")!.onclick = dismiss;
window.addEventListener("pagehide", () => watch(false, () => {}));
