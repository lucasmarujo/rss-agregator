import { $, all } from "./dom.ts";
import { type Link, readLink } from "./link.ts";
import { go } from "./navigate.ts";
import { isOwn, type SourceChange, sourceStore } from "./store.ts";

const { add, change, changes } = sourceStore;

/** Recado para a próxima lista, como "Tecnoblog saiu da sua lista". */
let notice: { text: string; removed?: string } | null = null;

const YOUTUBE = "Canal do YouTube";
const notifyLabels: Record<string, string> = { all: "Avisa de tudo", important: "Avisa só o importante", never: "Só na lista" };

function say(place: HTMLElement, text: string): void {
  place.textContent = text;
  place.hidden = !text;
}

/** Junta as fontes do servidor com o que foi mudado neste navegador. */
export function setUpSourceList(): void {
  const list = $(".source-list")!;
  const place = $(".notice")!;
  const model = $<HTMLTemplateElement>("#source-row")!.content.firstElementChild as HTMLElement;
  const fromServer = all(".source", list);

  function row(from: HTMLElement, id: string, values: SourceChange): HTMLElement {
    const node = from.cloneNode(true) as HTMLElement;
    const edit = $<HTMLAnchorElement>(".edit", node)!;
    const pause = $(".pause", node)!;
    node.dataset.id = id;
    node.classList.toggle("paused", Boolean(values.paused));
    if (values.name) $("h2", node)!.textContent = values.name;
    if (values.kind) $(".kind", node)!.textContent = values.kind;
    if (values.paused) $(".notify", node)!.textContent = "Pausada";
    else if (values.notify) $(".notify", node)!.textContent = notifyLabels[values.notify];
    edit.href = `/sources/${id}/edit`;
    pause.textContent = values.paused ? "Retomar" : "Pausar";
    // O nome da fonte diferencia os botões para quem usa leitor de tela.
    for (const action of [edit, pause, $(".remove", node)!]) {
      action.setAttribute("aria-label", `${action.textContent} ${$("h2", node)!.textContent}`);
    }
    return node;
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
    $(".no-sources")!.hidden = rows.length > 0;
  }

  function showNotice(): void {
    say(place, notice?.text ?? "");
    const removed = notice?.removed;
    notice = null;
    if (!removed) return;
    const undo = document.createElement("button");
    undo.type = "button";
    undo.textContent = "Desfazer";
    undo.addEventListener("click", () => {
      change(removed, { removed: false });
      show();
      say(place, "");
      $(`[data-id="${removed}"] .edit`)?.focus();
    });
    place.append(undo);
  }

  list.addEventListener("click", (event) => {
    const button = (event.target as Element).closest<HTMLElement>(".pause, .remove");
    if (!button) return;
    const source = button.closest<HTMLElement>(".source")!;
    const id = source.dataset.id!;
    if (button.matches(".pause")) {
      change(id, { paused: !changes()[id]?.paused });
      show();
      $(`[data-id="${id}"] .pause`)!.focus();
      return;
    }
    remove(id, $("h2", source)!.textContent!);
    show();
    showNotice();
    $("button", place)!.focus();
  });

  show();
  showNotice();
}

/** Tira a fonte da lista e deixa o recado com "Desfazer". */
function remove(id: string, name: string): void {
  change(id, { removed: true });
  notice = { text: `${name} saiu da sua lista.`, removed: id };
}

/** Deixa à vista os três primeiros temas e os marcados. O resto aparece em "Outro tema". */
function setUpTopics(form: HTMLFormElement): () => void {
  const others = all(".other", form);
  const more = $("#other-topics", form)!;
  more.addEventListener("click", () => {
    const hidden = others.filter((label) => label.hidden);
    for (const label of hidden) label.hidden = false;
    more.hidden = true;
    $("input", hidden[0])!.focus();
  });
  return () => {
    for (const label of others) label.hidden = !$<HTMLInputElement>("input", label)!.checked;
    more.hidden = others.every((label) => !label.hidden);
  };
}

const box = (form: HTMLFormElement, name: string) => $<HTMLInputElement>(`[name="${name}"]`, form);

/** Põe no formulário o que foi salvo. O que não foi mudado fica como veio do servidor. */
function fill(form: HTMLFormElement, values: SourceChange): void {
  if (values.name) box(form, "name")!.value = values.name;
  for (const input of all<HTMLInputElement>('[name="notify"]', form)) if (values.notify) input.checked = input.value === values.notify;
  for (const input of all<HTMLInputElement>('[name="topic"]', form)) if (values.topics) input.checked = values.topics.includes(input.value);
  for (const key of ["shorts", "lives"] as const) {
    const input = box(form, key);
    if (input && values[key] !== undefined) input.checked = values[key];
  }
}

/** Lê o formulário. Devolve `null`, e mostra o motivo, quando falta o nome. */
function read(form: HTMLFormElement): SourceChange & { name: string } | null {
  const name = box(form, "name")!;
  // Um nome só com espaços passa pelo "required", mas não serve.
  name.value = name.value.trim();
  if (!form.reportValidity()) return null;
  const choices = new FormData(form);
  return { name: name.value, topics: choices.getAll("topic").map(String), notify: String(choices.get("notify")) };
}

export function setUpNewSource(): void {
  const test = $<HTMLFormElement>("#test-source")!;
  const form = $<HTMLFormElement>("#source-form")!;
  const link = $<HTMLInputElement>("#source-link")!;
  const result = $("#test-result")!;
  const foldTopics = setUpTopics(form);
  let found: Link | null = null;
  /** Preenchido quando a fonte já existe, mas saiu da lista. */
  let known: string | undefined;

  link.addEventListener("input", () => {
    form.hidden = true;
    say(result, "");
  });

  test.addEventListener("submit", (event) => {
    event.preventDefault();
    form.hidden = true;
    found = readLink(link.value);
    if (!found) {
      say(result, "Não entendemos este endereço. Cole o link inteiro do site ou do canal, ou o @ dele.");
      link.focus();
      return;
    }
    const { address, kind, name } = found;
    const saved = changes();
    const fromServer = all(".known").find((item) => item.dataset.link === address);
    known = fromServer?.dataset.id ?? Object.keys(saved).find((id) => isOwn(id) && saved[id].link === address);
    if (known && !saved[known]?.removed) {
      say(result, "Você já segue esta fonte.");
      return;
    }
    form.reset();
    fill(form, { name: fromServer?.dataset.name ?? name, ...(known ? saved[known] : {}) });
    foldTopics();
    $("#source-kind")!.textContent = kind;
    form.hidden = false;
    say(result, "O endereço parece certo. O site ainda não busca na internet, então não há prévia.");
  });

  form.addEventListener("submit", (event) => {
    event.preventDefault();
    const values = found && read(form);
    if (!found || !values) return;
    if (known) change(known, { ...values, paused: false, removed: false });
    else add({ ...values, kind: found.kind, link: found.address });
    notice = { text: `${values.name} está na sua lista.` };
    // Um segundo clique em "Salvar" não adiciona de novo.
    found = null;
    go("/sources");
  });
}

export function setUpEditSource(): void {
  const form = $<HTMLFormElement>("#edit-source")!;
  const id = form.dataset.id!;
  const saved = changes()[id];
  const kind = form.dataset.kind ?? saved?.kind;
  const link = form.dataset.link ?? saved?.link;
  // Sem dados do servidor nem do navegador, fica o recado de que a fonte não está salva.
  if (!kind || !link) return;

  const title = $("#source-title")!;
  const pause = $("#pause")!;
  const isChannel = kind === YOUTUBE;

  const show = () => {
    const now = changes()[id] ?? {};
    if (now.name) title.textContent = now.name;
    $("#source-state")!.textContent = now.removed ? `${kind}. Fora da sua lista. Salve para voltar a seguir.`
      : now.paused ? `${kind}. Pausada: não busca nada novo.`
      : `${kind}: ${link}`;
    pause.textContent = now.paused ? "Retomar fonte" : "Pausar fonte";
    $(".actions.first", form)!.hidden = Boolean(now.removed);
  };

  fill(form, saved ?? {});
  setUpTopics(form)();
  $("#channel-options")!.hidden = !isChannel;
  show();
  document.title = document.title.replace("Editar fonte", `Editar ${title.textContent}`);
  form.hidden = false;

  pause.addEventListener("click", () => {
    change(id, { paused: !changes()[id]?.paused });
    show();
  });
  $("#remove")!.addEventListener("click", () => {
    remove(id, title.textContent!);
    go("/sources");
  });
  form.addEventListener("submit", (event) => {
    event.preventDefault();
    const values = read(form);
    if (!values) return;
    if (isChannel) {
      values.shorts = box(form, "shorts")!.checked;
      values.lives = box(form, "lives")!.checked;
    }
    change(id, { ...values, removed: false });
    notice = { text: `Mudanças em ${values.name} salvas.` };
    go("/sources");
  });
}
