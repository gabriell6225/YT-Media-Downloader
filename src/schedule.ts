export function localTime(ms: number) {
  const date = new Date(ms);
  return new Date(ms - date.getTimezoneOffset() * 60000)
    .toISOString()
    .slice(0, 16);
}
export function parseTime(value: string, now = Date.now()) {
  const time = new Date(value).getTime();
  if (!Number.isFinite(time) || time <= now || localTime(time) !== value)
    throw new Error("Escolha uma data e hora locais futuras.");
  return time;
}

export function scheduleField(
  id: string,
  changed?: (enabled: boolean) => void,
) {
  const el = document.getElementById(id)!;
  el.innerHTML =
    (changed
      ? '<label class="switchTime"><input type="checkbox" id="' +
        id +
        'On"> Agendar download</label>'
      : "") +
    '<div class="timeBox"><label>Data e hora local<input type="datetime-local" id="' +
    id +
    'At"></label><div class="shortcuts"><button type="button">Em 2 min</button><button type="button">Em 1 hora</button><button type="button">Amanhã</button></div><p></p></div>';
  const toggle = el.querySelector<HTMLInputElement>("input[type=checkbox]");
  const box = el.querySelector<HTMLElement>(".timeBox")!;
  const input = el.querySelector<HTMLInputElement>(
    "input[type=datetime-local]",
  )!;
  function preset(index: number) {
    const d = new Date();
    if (index === 2) d.setDate(d.getDate() + 1);
    else d.setMinutes(d.getMinutes() + (index === 0 ? 2 : 60));
    input.value = localTime(d.getTime());
  }
  el.querySelectorAll("button").forEach(
    (b, i) => (b.onclick = () => preset(i)),
  );
  function update() {
    box.hidden = !!toggle && !toggle.checked;
    input.disabled = box.hidden;
    if (!box.hidden && !input.value) preset(0);
    changed?.(!box.hidden);
  }
  if (toggle) toggle.onchange = update;
  return {
    reset(privateMode: boolean, time?: number | null) {
      el.querySelector("p")!.textContent = privateMode
        ? "No modo incógnito, o agendamento é descartado ao fechar o app."
        : "Se o app estiver fechado nesse horário, a tarefa entrará na fila ao reabrir.";
      input.value = time ? localTime(time) : "";
      if (toggle) toggle.checked = false;
      update();
    },
    value: () => (box.hidden ? null : parseTime(input.value)),
  };
}
