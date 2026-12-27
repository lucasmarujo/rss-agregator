import { $, all } from "./dom.ts";
import { isOwn, keep } from "./store.ts";
import { fold, splitKeywords } from "./text.ts";
import { clampWeight, MAX_WEIGHT } from "./weight.ts";

/** O que a pessoa mudou num tema, ou o tema inteiro que ela criou. */
interface TopicChange {
  name?: string;
  keywords?: string[];
  /** De 0 a 40. */
  weight?: number;
  /** Desligado: as palavras continuam salvas, mas não contam na escolha das notícias. */
  off?: boolean;
}

const { add, change, changes } = keep<TopicChange>("topics");
/** Quanto cada clique em − ou + muda. Arrastar a onda muda de 1 em 1. */
const STEP = 2;

const slider = (topic: HTMLElement) => $<HTMLInputElement>(".weight input", topic)!;
const nameOf = (topic: HTMLElement) => $("h2", topic)!.textContent!;

function showWeight(topic: HTMLElement, weight: number): void {
  slider(topic).value = String(weight);
  $(".weight", topic)!.style.setProperty("--weight", String(weight));
  $(".weight-number", topic)!.textContent = String(weight);
  // Só parece desligado: um botão desligado de verdade perderia o foco do teclado.
  $(".less", topic)!.setAttribute("aria-disabled", String(weight === 0));
  $(".more", topic)!.setAttribute("aria-disabled", String(weight === MAX_WEIGHT));
}

/** Põe na linha o que foi salvo. O que não foi mudado fica como veio do servidor. */
function fill(topic: HTMLElement, values: TopicChange): void {
  if (values.name) ($("h2 a", topic) ?? $("h2", topic))!.textContent = values.name;
  if (values.keywords) $(".keywords", topic)!.textContent = values.keywords.join(", ");
  showWeight(topic, clampWeight(values.weight ?? slider(topic).valueAsNumber));
  topic.classList.toggle("off", Boolean(values.off));
  $<HTMLInputElement>(".switch", topic)!.checked = !values.off;
  // O nome do tema diferencia os controles para quem usa leitor de tela.
  const name = nameOf(topic);
  slider(topic).setAttribute("aria-label", `Peso de ${name}`);
  $(".less", topic)!.setAttribute("aria-label", `Diminuir o peso de ${name}`);
  $(".more", topic)!.setAttribute("aria-label", `Aumentar o peso de ${name}`);
  $(".switch", topic)!.setAttribute("aria-label", `Usar o tema ${name}`);
}

export function setUpTopicList(): void {
  const list = $(".topic-list")!;
  const model = $<HTMLTemplateElement>("#topic-row")!.content.firstElementChild as HTMLElement;

  function append(id: string, values: TopicChange): void {
    const topic = model.cloneNode(true) as HTMLElement;
    topic.dataset.id = id;
    fill(topic, values);
    list.append(topic);
    list.hidden = false;
    $(".no-topics")!.hidden = true;
  }

  const saved = changes();
  for (const topic of all(".topic-row", list)) fill(topic, saved[topic.dataset.id!] ?? {});
  for (const [id, values] of Object.entries(saved)) if (isOwn(id)) append(id, values);

  list.addEventListener("click", (event) => {
    const button = (event.target as Element).closest<HTMLElement>(".less, .more");
    if (!button) return;
    const topic = button.closest<HTMLElement>(".topic-row")!;
    const weight = clampWeight(slider(topic).valueAsNumber + (button.matches(".more") ? STEP : -STEP));
    showWeight(topic, weight);
    change(topic.dataset.id!, { weight });
  });
  // A onda acompanha o dedo, e o peso só é salvo quando ele solta.
  list.addEventListener("input", (event) => {
    const input = event.target as HTMLInputElement;
    if (input.type === "range") showWeight(input.closest<HTMLElement>(".topic-row")!, input.valueAsNumber);
  });
  list.addEventListener("change", (event) => {
    const input = event.target as HTMLInputElement;
    const topic = input.closest<HTMLElement>(".topic-row")!;
    if (input.type === "range") {
      change(topic.dataset.id!, { weight: input.valueAsNumber });
    } else {
      topic.classList.toggle("off", !input.checked);
      change(topic.dataset.id!, { off: !input.checked });
    }
  });

  const form = $<HTMLFormElement>("#new-topic")!;
  const name = $<HTMLInputElement>("#topic-name")!;
  const keywords = $<HTMLInputElement>("#topic-keywords")!;
  const result = $("#topic-result")!;
  const say = (text: string) => {
    result.textContent = text;
    result.hidden = !text;
  };
  form.addEventListener("input", () => say(""));
  form.addEventListener("submit", (event) => {
    event.preventDefault();
    // Só espaços e vírgulas passam pelo "required", mas não servem.
    name.value = name.value.trim();
    const words = splitKeywords(keywords.value);
    keywords.value = words.join(", ");
    if (!form.reportValidity()) return;
    if (all(".topic-row", list).some((topic) => fold(nameOf(topic)) === fold(name.value))) {
      say("Você já tem um tema com este nome.");
      name.focus();
      return;
    }
    const values = { name: name.value, keywords: words, weight: Number(form.dataset.weight) };
    append(add(values), values);
    form.reset();
    say(`${values.name} está nos seus temas.`);
  });
}
