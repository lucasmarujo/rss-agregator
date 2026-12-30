import { attempt, once, send, submit } from "./api.ts";
import { $ } from "./dom.ts";
import { t } from "./lang.ts";
import { go, refresh } from "./navigate.ts";
import { leaveNotice, say, showNotice } from "./notice.ts";
import { splitKeywords } from "./text.ts";
import { clampWeight, MAX_WEIGHT } from "./weight.ts";

/** Quanto cada clique em − ou + muda. Arrastar a onda muda de 1 em 1. */
const STEP = 2;
/** Espera depois do último clique em − ou +, para vários cliques virarem um pedido só. */
const PAUSE = 400;

const pathOf = (id: string) => `/topics/${id}`;
const slider = (topic: HTMLElement) => $<HTMLInputElement>(".weight input", topic)!;

function showWeight(topic: HTMLElement, weight: number): void {
  slider(topic).value = String(weight);
  $(".weight", topic)!.style.setProperty("--weight", String(weight));
  $(".weight-number", topic)!.textContent = String(weight);
  // Só parece desligado: um botão desligado de verdade perderia o foco do teclado.
  $(".less", topic)!.setAttribute("aria-disabled", String(weight === 0));
  $(".more", topic)!.setAttribute("aria-disabled", String(weight === MAX_WEIGHT));
}

/** O nome do tema diferencia os controles para quem usa leitor de tela. */
function nameWeight(topic: HTMLElement): void {
  const name = topic.dataset.name!;
  slider(topic).setAttribute("aria-label", t(`Peso de ${name}`, `Weight of ${name}`));
  $(".less", topic)!.setAttribute("aria-label", t(`Diminuir o peso de ${name}`, `Lower the weight of ${name}`));
  $(".more", topic)!.setAttribute("aria-label", t(`Aumentar o peso de ${name}`, `Raise the weight of ${name}`));
}

/** Liga as ondas de peso que estão em `area`. Cada uma fica dentro de um bloco com o `data-id` do tema. */
function setUpWeights(area: HTMLElement, save: (id: string, weight: number) => void): void {
  const topicOf = (inside: Element) => inside.closest<HTMLElement>("[data-id]")!;
  area.addEventListener("click", (event) => {
    const button = (event.target as Element).closest(".less, .more");
    if (!button) return;
    const topic = topicOf(button);
    const weight = clampWeight(slider(topic).valueAsNumber + (button.matches(".more") ? STEP : -STEP));
    showWeight(topic, weight);
    save(topic.dataset.id!, weight);
  });
  // A onda acompanha o dedo, e o peso só é salvo quando ele solta.
  area.addEventListener("input", (event) => {
    const input = event.target as HTMLInputElement;
    if (input.type === "range") showWeight(topicOf(input), input.valueAsNumber);
  });
  area.addEventListener("change", (event) => {
    const input = event.target as HTMLInputElement;
    if (input.type === "range") save(topicOf(input).dataset.id!, input.valueAsNumber);
  });
}

/** Lê o nome e as palavras. Devolve `null`, e mostra o motivo, quando algo não serve. */
function read(form: HTMLFormElement): { name: string; keywords: string[] } | null {
  const name = $<HTMLInputElement>("#topic-name", form)!;
  const words = $<HTMLInputElement>("#topic-keywords", form)!;
  // Só espaços e vírgulas passam pelo "required", mas não servem.
  name.value = name.value.trim();
  const keywords = splitKeywords(words.value);
  words.value = keywords.join(", ");
  return form.reportValidity() ? { name: name.value, keywords } : null;
}

export function setUpTopicList(): void {
  const list = $(".topic-list")!;
  const place = $("#topics-notice")!;
  const waiting = new Map<string, number>();

  for (const topic of list.querySelectorAll<HTMLElement>(".topic-row")) {
    nameWeight(topic);
    showWeight(topic, slider(topic).valueAsNumber);
  }

  /** Quando a mudança não é aceita, a página volta a mostrar o que está salvo. */
  const change = async (path: string, body: object) => {
    const saved = await attempt(place, async () => { await send("PUT", path, body); });
    if (!saved) {
      leaveNotice({ text: place.textContent! });
      refresh();
    }
  };

  setUpWeights(list, (id, weight) => {
    clearTimeout(waiting.get(id));
    waiting.set(id, window.setTimeout(() => void change(`${pathOf(id)}/weight`, { weight }), PAUSE));
  });
  list.addEventListener("change", (event) => {
    const input = event.target as HTMLInputElement;
    if (!input.matches(".switch")) return;
    const topic = input.closest<HTMLElement>(".topic-row")!;
    topic.classList.toggle("off", !input.checked);
    void change(`${pathOf(topic.dataset.id!)}/enabled`, { enabled: input.checked });
  });

  const form = $<HTMLFormElement>("#new-topic")!;
  const result = $("#topic-result")!;
  form.addEventListener("input", () => say(result, ""));
  form.addEventListener("submit", (event) => {
    event.preventDefault();
    const values = read(form);
    if (!values) return;
    void submit(form, result, async () => {
      await send("POST", "/topics", { ...values, weight: Number(form.dataset.weight) });
      leaveNotice({ text: t(`${values.name} está nos seus temas.`, `${values.name} is in your topics.`) });
      go("/topics");
    });
  });

  showNotice(place, (removed) => void attempt(place, async () => {
    await send("PUT", `${pathOf(removed)}/restore`);
    refresh(`[data-id="${removed}"] .edit`);
  }));
}

/** Tira o tema da conta e volta para a lista, onde dá para desfazer. */
function setUpRemove(button: HTMLElement, place: HTMLElement, id: string, name: string): void {
  button.addEventListener("click", () => void once(button, place, async () => {
    await send("DELETE", pathOf(id));
    leaveNotice({ text: t(`${name} saiu dos seus temas.`, `${name} was removed from your topics.`), removed: id });
    go("/topics");
  }));
}

/** Liga "Deixar de seguir", na página do tema. */
export function setUpTopic(): void {
  const leave = $("#leave-topic")!;
  setUpRemove(leave, $("#topic-notice")!, leave.dataset.id!, leave.dataset.name!);
}

export function setUpEditTopic(): void {
  const form = $<HTMLFormElement>("#edit-topic")!;
  const path = pathOf(form.dataset.id!);
  const result = $("#topic-result", form)!;
  showWeight(form, slider(form).valueAsNumber);
  nameWeight(form);
  // Aqui o peso só é salvo com o resto, em "Salvar mudanças".
  setUpWeights(form, () => {});
  form.hidden = false;

  setUpRemove($("#remove-topic", form)!, result, form.dataset.id!, form.dataset.name!);
  form.addEventListener("input", () => say(result, ""));
  form.addEventListener("submit", (event) => {
    event.preventDefault();
    const values = read(form);
    if (!values) return;
    void submit(form, result, async () => {
      await send("PUT", path, { ...values, weight: slider(form).valueAsNumber });
      leaveNotice({ text: t(`Mudanças em ${values.name} salvas.`, `Changes to ${values.name} saved.`) });
      go("/topics");
    });
  });
}
