import { $, all } from "./dom.ts";
import { go } from "./navigate.ts";
import { leaveNotice, say, showNotice } from "./notice.ts";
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
  /** Fora da lista. Os dados ficam, para dar para desfazer. */
  removed?: boolean;
}

const { add, change, changes } = keep<TopicChange>("topics");
/** Quanto cada clique em − ou + muda. Arrastar a onda muda de 1 em 1. */
const STEP = 2;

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
function nameWeight(topic: HTMLElement, name: string): void {
  slider(topic).setAttribute("aria-label", `Peso de ${name}`);
  $(".less", topic)!.setAttribute("aria-label", `Diminuir o peso de ${name}`);
  $(".more", topic)!.setAttribute("aria-label", `Aumentar o peso de ${name}`);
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

/** Deixa as opções de tema de uma fonte iguais à lista de temas: com os criados, sem os apagados e com os nomes novos. */
export function refreshTopicOptions(options: HTMLElement): void {
  const saved = changes();
  for (const input of all<HTMLInputElement>('[name="topic"]', options)) {
    const label = input.closest<HTMLElement>(".option")!;
    const values = saved[input.value];
    if (values?.removed) label.remove();
    else if (values?.name) $("span", label)!.textContent = values.name;
  }
  for (const [id, values] of Object.entries(saved)) {
    if (!isOwn(id) || values.removed || !values.name) continue;
    const label = document.createElement("label");
    const input = document.createElement("input");
    const name = document.createElement("span");
    label.className = "option";
    input.type = "checkbox";
    input.name = "topic";
    input.value = id;
    name.textContent = values.name;
    label.append(input, name);
    $("#other-topics", options)!.before(label);
  }
  // Os três primeiros ficam sempre à vista, como no servidor.
  all(".option", options).forEach((label, index) => label.classList.toggle("other", index > 2));
}

/** Diz se outro tema da lista já usa este nome. */
function isTaken(name: string, id?: string): boolean {
  const saved = changes();
  const names = new Map(all("main [data-name]").map((topic) => [topic.dataset.id!, topic.dataset.name!]));
  for (const [key, values] of Object.entries(saved)) if (values.name) names.set(key, values.name);
  return [...names].some(([key, other]) => key !== id && !saved[key]?.removed && fold(other) === fold(name));
}

/** Lê o nome e as palavras. Devolve `null`, e mostra o motivo, quando algo não serve. */
function read(form: HTMLFormElement, id?: string): { name: string; keywords: string[] } | null {
  const name = $<HTMLInputElement>("#topic-name", form)!;
  const words = $<HTMLInputElement>("#topic-keywords", form)!;
  // Só espaços e vírgulas passam pelo "required", mas não servem.
  name.value = name.value.trim();
  const keywords = splitKeywords(words.value);
  words.value = keywords.join(", ");
  if (!form.reportValidity()) return null;
  if (isTaken(name.value, id)) {
    say($("#topic-result", form)!, "Você já tem um tema com este nome.");
    name.focus();
    return null;
  }
  return { name: name.value, keywords };
}

/** Junta os temas do servidor com o que foi mudado neste navegador. */
export function setUpTopicList(): void {
  const list = $(".topic-list")!;
  const place = $("#topics-notice")!;
  const model = $<HTMLTemplateElement>("#topic-row")!.content.firstElementChild as HTMLElement;
  const fromServer = all(".topic-row", list);

  function row(from: HTMLElement, id: string, values: TopicChange): HTMLElement {
    const topic = from.cloneNode(true) as HTMLElement;
    topic.dataset.id = id;
    if (values.name) ($("h2 a", topic) ?? $("h2", topic))!.textContent = values.name;
    if (values.keywords) $(".keywords", topic)!.textContent = values.keywords.join(", ");
    showWeight(topic, clampWeight(values.weight ?? slider(topic).valueAsNumber));
    topic.classList.toggle("off", Boolean(values.off));
    const name = $("h2", topic)!.textContent!;
    const use = $<HTMLInputElement>(".switch", topic)!;
    const edit = $<HTMLAnchorElement>(".edit", topic)!;
    use.checked = !values.off;
    use.setAttribute("aria-label", `Usar o tema ${name}`);
    edit.href = `/topics/${id}/edit`;
    edit.setAttribute("aria-label", `Editar ${name}`);
    nameWeight(topic, name);
    return topic;
  }

  function show(): void {
    const saved = changes();
    const rows = fromServer
      .filter((from) => !saved[from.dataset.id!]?.removed)
      .map((from) => row(from, from.dataset.id!, saved[from.dataset.id!] ?? {}));
    for (const [id, values] of Object.entries(saved)) {
      if (isOwn(id) && !values.removed) rows.push(row(model, id, values));
    }
    list.replaceChildren(...rows);
    list.hidden = !rows.length;
    $(".no-topics")!.hidden = rows.length > 0;
  }

  setUpWeights(list, (id, weight) => change(id, { weight }));
  list.addEventListener("change", (event) => {
    const input = event.target as HTMLInputElement;
    if (!input.matches(".switch")) return;
    const topic = input.closest<HTMLElement>(".topic-row")!;
    topic.classList.toggle("off", !input.checked);
    change(topic.dataset.id!, { off: !input.checked });
  });

  const form = $<HTMLFormElement>("#new-topic")!;
  const result = $("#topic-result")!;
  form.addEventListener("input", () => say(result, ""));
  form.addEventListener("submit", (event) => {
    event.preventDefault();
    const values = read(form);
    if (!values) return;
    add({ ...values, weight: Number(form.dataset.weight) });
    show();
    form.reset();
    say(result, `${values.name} está nos seus temas.`);
  });

  show();
  showNotice(place, (removed) => {
    change(removed, { removed: false });
    show();
    $(`[data-id="${removed}"] .edit`)?.focus();
  });
}

export function setUpEditTopic(): void {
  const form = $<HTMLFormElement>("#edit-topic")!;
  const id = form.dataset.id!;
  const saved: TopicChange = changes()[id] ?? {};
  const name = $<HTMLInputElement>("#topic-name", form)!;
  const keywords = $<HTMLInputElement>("#topic-keywords", form)!;
  if (saved.name) name.value = saved.name;
  // Sem dados do servidor nem do navegador, fica o recado de que o tema não está salvo.
  if (!name.value) return;
  if (saved.keywords) keywords.value = saved.keywords.join(", ");
  const current = name.value;
  $("#topic-state")!.textContent = saved.removed
    ? `${current} está fora dos seus temas. Salve para voltar a usar.`
    : `As notícias com estas palavras entram em ${current}.`;
  $("#remove-topic", form)!.hidden = Boolean(saved.removed);
  document.title = document.title.replace("Editar tema", `Editar ${current}`);
  showWeight(form, clampWeight(saved.weight ?? slider(form).valueAsNumber));
  nameWeight(form, current);
  // Aqui o peso só é salvo com o resto, em "Salvar mudanças".
  setUpWeights(form, () => {});
  form.hidden = false;

  $("#remove-topic", form)!.addEventListener("click", () => {
    change(id, { removed: true });
    leaveNotice({ text: `${current} saiu dos seus temas.`, removed: id });
    go("/topics");
  });
  form.addEventListener("input", () => say($("#topic-result", form)!, ""));
  form.addEventListener("submit", (event) => {
    event.preventDefault();
    const values = read(form, id);
    if (!values) return;
    change(id, { ...values, weight: slider(form).valueAsNumber, removed: false });
    leaveNotice({ text: `Mudanças em ${values.name} salvas.` });
    go("/topics");
  });
}
