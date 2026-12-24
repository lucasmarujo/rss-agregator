import { $, all } from "./dom.ts";
import { type Link, readLink } from "./link.ts";
import { go } from "./navigate.ts";
import { addSource, ownSources } from "./store.ts";

/** Recado para a próxima lista, como "Tecnoblog está na sua lista". */
let notice = "";

const notifyLabels: Record<string, string> = { all: "Avisa de tudo", important: "Avisa só o importante", never: "Só na lista" };

function say(place: HTMLElement, text: string): void {
  place.textContent = text;
  place.hidden = !text;
}

/** Junta à lista do servidor as fontes salvas neste navegador. */
export function setUpSourceList(): void {
  const list = $(".source-list")!;
  for (const source of ownSources()) {
    const row = document.createElement("li");
    const name = document.createElement("h2");
    const about = document.createElement("p");
    row.className = "source";
    name.textContent = source.name;
    about.textContent = `${source.kind}, ${notifyLabels[source.notify]}`;
    row.append(name, about);
    list.append(row);
  }
  list.hidden = !list.children.length;
  $(".no-sources")!.hidden = !list.hidden;
  say($(".notice")!, notice);
  notice = "";
}

export function setUpNewSource(): void {
  const test = $<HTMLFormElement>("#test-source")!;
  const form = $<HTMLFormElement>("#source-form")!;
  const link = $<HTMLInputElement>("#source-link")!;
  const name = $<HTMLInputElement>("#source-name")!;
  const result = $("#test-result")!;
  const others = all(".other", form);
  const more = $("#other-topics")!;
  let found: Link | null = null;

  const showOthers = (shown: boolean) => {
    for (const label of others) label.hidden = !shown;
    more.hidden = shown || !others.length;
  };
  more.addEventListener("click", () => {
    showOthers(true);
    $("input", others[0])!.focus();
  });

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
    const followed = [...all(".followed").map((item) => item.dataset.link), ...ownSources().map((source) => source.link)];
    if (followed.includes(found.address)) {
      say(result, "Você já segue esta fonte.");
      return;
    }
    form.reset();
    showOthers(false);
    $("#source-kind")!.textContent = found.kind;
    name.value = found.name;
    form.hidden = false;
    say(result, "O endereço parece certo. O site ainda não busca na internet, então não há prévia.");
  });

  form.addEventListener("submit", (event) => {
    event.preventDefault();
    if (!found) return;
    // Um nome só com espaços passa pelo "required", mas não serve.
    name.value = name.value.trim();
    if (!form.reportValidity()) return;
    const choices = new FormData(form);
    addSource({
      name: name.value,
      kind: found.kind,
      link: found.address,
      topics: choices.getAll("topic").map(String),
      notify: String(choices.get("notify")),
    });
    notice = `${name.value} está na sua lista.`;
    // Um segundo clique em "Salvar" não adiciona de novo.
    found = null;
    go("/sources");
  });
}
