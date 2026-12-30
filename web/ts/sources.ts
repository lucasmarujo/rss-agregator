import { attempt, send, submit } from "./api.ts";
import { $, all } from "./dom.ts";
import { t } from "./lang.ts";
import { go, refresh } from "./navigate.ts";
import { leaveNotice, say, showNotice } from "./notice.ts";

/** O que o teste achou, como em `routes/sources.rs`. */
interface Found { name: string; kind: string; is_channel: boolean; titles: string[] }

const pathOf = (id: string) => `/sources/${id}`;

export function setUpSourceList(): void {
  const list = $(".source-list")!;
  const place = $(".notice")!;

  list.addEventListener("click", (event) => {
    const button = (event.target as Element).closest<HTMLElement>(".pause, .remove");
    if (!button) return;
    const source = button.closest<HTMLElement>(".source")!;
    const id = source.dataset.id!;
    const name = $("h2", source)!.textContent!;
    void attempt(place, async () => {
      if (button.matches(".pause")) {
        await send("PUT", `${pathOf(id)}/paused`, { paused: !source.classList.contains("paused") });
        refresh(`[data-id="${id}"] .pause`);
      } else {
        await remove(id, name);
        refresh(".notice button");
      }
    });
  });

  showNotice(place, (removed) => void attempt(place, async () => {
    await send("PUT", `${pathOf(removed)}/follow`);
    refresh(`[data-id="${removed}"] .edit`);
  }));
}

/** Tira a fonte da conta e deixa o recado com "Desfazer". */
async function remove(id: string, name: string): Promise<void> {
  await send("DELETE", pathOf(id));
  leaveNotice({ text: t(`${name} saiu da sua lista.`, `${name} was removed from your list.`), removed: id });
}

/** Deixa à vista os três primeiros temas e os marcados. O resto aparece em "Outro tema". */
function foldTopics(form: HTMLFormElement): void {
  const more = $("#other-topics", form);
  if (!more) return;
  const others = all(".other", more.parentElement!);
  for (const label of others) label.hidden = !$<HTMLInputElement>("input", label)!.checked;
  more.hidden = others.every((label) => !label.hidden);
  more.onclick = () => {
    const hidden = others.filter((label) => label.hidden);
    for (const label of hidden) label.hidden = false;
    more.hidden = true;
    $("input", hidden[0])!.focus();
  };
}

const box = (form: HTMLFormElement, name: string) => $<HTMLInputElement>(`[name="${name}"]`, form)!;

/** Lê o formulário. Devolve `null`, e mostra o motivo, quando falta o nome. */
function read(form: HTMLFormElement) {
  const name = box(form, "name");
  // Um nome só com espaços passa pelo "required", mas não serve.
  name.value = name.value.trim();
  if (!form.reportValidity()) return null;
  const choices = new FormData(form);
  return {
    name: name.value,
    topics: choices.getAll("topic").map(Number),
    notify: String(choices.get("notify")),
    shorts: box(form, "shorts").checked,
  };
}

export function setUpNewSource(): void {
  const test = $<HTMLFormElement>("#test-source")!;
  const form = $<HTMLFormElement>("#source-form")!;
  const link = $<HTMLInputElement>("#source-link")!;
  const result = $("#test-result")!;
  let tested = "";

  link.addEventListener("input", () => {
    form.hidden = true;
    say(result, "");
  });

  test.addEventListener("submit", (event) => {
    event.preventDefault();
    form.hidden = true;
    const typed = link.value.trim();
    void submit(test, result, async () => {
      say(result, t("Testando. Pode levar alguns segundos.", "Testing. It may take a few seconds."));
      const found = await send("POST", "/sources/test", { link: typed }) as Found;
      // A pessoa mudou o link enquanto o teste rodava.
      if (link.value.trim() !== typed) return;
      tested = typed;
      form.reset();
      box(form, "name").value = found.name.slice(0, box(form, "name").maxLength);
      foldTopics(form);
      $("#source-kind")!.textContent = found.kind;
      $("#channel-options")!.hidden = !found.is_channel;
      $("#found-titles")!.replaceChildren(...found.titles.map((title) => {
        const item = document.createElement("li");
        item.textContent = title;
        return item;
      }));
      form.hidden = false;
      say($("#source-result")!, "");
      say(result, t("Funciona. Confira as últimas publicações e salve.", "It works. Check the latest posts and save."));
    });
  });

  form.addEventListener("submit", (event) => {
    event.preventDefault();
    const values = read(form);
    if (!values) return;
    void submit(form, $("#source-result")!, async () => {
      await send("POST", "/sources", { link: tested, ...values });
      leaveNotice({ text: t(`${values.name} está na sua lista. As notícias chegam em alguns minutos.`, `${values.name} is in your list. The news arrives in a few minutes.`) });
      go("/sources");
    });
  });

  $(".ready")?.addEventListener("click", (event) => {
    const button = (event.target as Element).closest(".follow");
    if (!button) return;
    const source = button.closest<HTMLElement>(".source")!;
    void attempt($("#ready-result")!, async () => {
      await send("PUT", `${pathOf(source.dataset.id!)}/follow`);
      leaveNotice({ text: `${$("h2", source)!.textContent} ${t("está na sua lista.", "is in your list.")}` });
      go("/sources");
    });
  });
}

export function setUpEditSource(): void {
  const form = $<HTMLFormElement>("#edit-source")!;
  const path = pathOf(form.dataset.id!);
  const name = $("#source-title")!.textContent!;
  const result = $("#source-result")!;

  foldTopics(form);
  $("#channel-options")!.hidden = form.dataset.channel === undefined;
  form.hidden = false;

  $("#pause")!.addEventListener("click", () => void attempt(result, async () => {
    const paused = form.dataset.paused === undefined;
    await send("PUT", `${path}/paused`, { paused });
    leaveNotice({ text: paused
      ? t(`${name} está pausada. As notícias dela não aparecem.`, `${name} is paused. Its news does not appear.`)
      : t(`${name} voltou.`, `${name} is back.`) });
    go("/sources");
  }));
  $("#remove")!.addEventListener("click", () => void attempt(result, async () => {
    await remove(form.dataset.id!, name);
    go("/sources");
  }));
  form.addEventListener("submit", (event) => {
    event.preventDefault();
    const values = read(form);
    if (!values) return;
    void submit(form, result, async () => {
      await send("PUT", path, values);
      leaveNotice({ text: t(`Mudanças em ${values.name} salvas.`, `Changes to ${values.name} saved.`) });
      go("/sources");
    });
  });
}
