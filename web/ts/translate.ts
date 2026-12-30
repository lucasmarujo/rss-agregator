import { $, all } from "./dom.ts";
import { t } from "./lang.ts";
import { languageOf } from "./text.ts";

/** Traduz as notícias para o idioma da página, com o tradutor que vem no navegador. Nenhum texto sai do aparelho. */

/** Uma notícia da lista, ou a notícia aberta. O idioma dela é descoberto pelo texto todo. */
const STORIES = ".lead, .news, .card, .next, .reading .article-head, .reading .article-text";
/** O que vem escrito da fonte. O que é do site já chega no idioma certo. */
const TEXTS = "h1, :is(.news, .next) :is(h2, h3) a, .card h3 a, .summary, .detail, .article-text :is(h2, p, li, blockquote)";
const MEMORY = "translations";
/** O idioma em que a pessoa fechou o recado do canto. */
const REFUSED = "translation-refused";

interface Part { place: HTMLElement; text: string; from: string }

/** O que já foi traduzido nesta aba, para a página seguinte aparecer pronta. */
const known = new Map<string, string>();
const keyOf = (text: string, to: string) => `${to}:${text}`;
const translators = new Map<string, Promise<Translator>>();
let turn = 0;

function remember(): void {
  try {
    sessionStorage.setItem(MEMORY, JSON.stringify([...known]));
  } catch { /* sem espaço, ou bloqueado: a tradução é feita de novo */ }
}

/** Troca o texto e guarda o original, que a busca de Hoje também procura. */
function show({ place, text }: Part, translated: string): void {
  place.dataset.original = text;
  place.textContent = translated;
  if (place.closest(".article-head, .article-text")) $(".story")!.classList.add("translated");
  // Os botões dizem o título para quem usa leitor de tela.
  for (const button of all("[aria-label]", place.closest(STORIES)!)) {
    button.setAttribute("aria-label", button.getAttribute("aria-label")!.replace(text, () => translated));
  }
  if (place.matches(".article-head h1")) document.title = document.title.replace(text, () => translated);
}

/** O que falta traduzir na página, na ordem em que aparece. */
function partsToTranslate(to: string): Part[] {
  const parts: Part[] = [];
  for (const story of all(STORIES)) {
    const places = all(TEXTS, story).filter((place) => place.translate && !place.dataset.original && place.textContent.trim());
    const from = languageOf(places.map((place) => place.textContent).join(" "));
    if (from !== to) parts.push(...places.map((place) => ({ place, text: place.textContent.trim(), from })));
  }
  return parts.filter((part) => {
    const translated = known.get(keyOf(part.text, to));
    if (translated !== undefined) show(part, translated);
    return translated === undefined;
  });
}

function translatorFor(from: string, to: string, progress?: (loaded: number) => void): Promise<Translator> {
  const pair = `${from}-${to}`;
  let translator = translators.get(pair);
  if (!translator) {
    translator = Translator.create({
      sourceLanguage: from,
      targetLanguage: to,
      monitor: (monitor) => monitor.addEventListener("downloadprogress", (event) => progress?.((event as ProgressEvent).loaded)),
    });
    translator.catch(() => translators.delete(pair));
    translators.set(pair, translator);
  }
  return translator;
}

async function translate(parts: Part[], to: string, mine: number): Promise<void> {
  for (const part of parts) {
    // A pessoa já foi para outra página.
    if (mine !== turn) break;
    try {
      // A manchete aparece duas vezes em Hoje.
      const key = keyOf(part.text, to);
      const translated = known.get(key) ?? await (await translatorFor(part.from, to)).translate(part.text);
      known.set(key, translated);
      if (mine === turn) show(part, translated);
    } catch { /* este trecho fica no idioma original */ }
  }
  remember();
}

/** O recado do canto. Fechado, ele só volta em outra visita ou se a pessoa trocar o idioma. */
function openBox(message: string, to: string, close: string): { box: HTMLElement; text: HTMLElement; no: HTMLElement } | null {
  if ($("#translation-offer") || sessionStorage.getItem(REFUSED) === to) return null;
  const box = document.createElement("div");
  box.id = "translation-offer";
  box.setAttribute("role", "status");
  const text = document.createElement("p");
  text.textContent = message;
  const no = document.createElement("button");
  no.type = "button";
  no.className = "button soft small";
  no.textContent = close;
  no.addEventListener("click", () => {
    sessionStorage.setItem(REFUSED, to);
    box.remove();
  });
  box.append(text, no);
  document.body.append(box);
  return { box, text, no };
}

/** Diz por que as notícias continuam no idioma original. */
function explain(to: string): void {
  openBox(t(
    "Este navegador não traduz as notícias, então elas ficam no idioma original. Para ler em português, abra o site no Chrome ou no Edge.",
    "This browser cannot translate the stories, so they stay in their original language. To read them in English, open the site in Chrome or Edge.",
  ), to, t("Entendi", "Got it"));
}

/** Pergunta antes de baixar o tradutor. O navegador só deixa baixar depois de um clique. */
function offer(from: string, to: string): void {
  const opened = openBox(t(
    "Traduzir as notícias para o português? O navegador baixa o tradutor uma vez só, de graça.",
    "Translate the stories into English? The browser downloads the translator only once, for free.",
  ), to, t("Agora não", "Not now"));
  if (!opened) return;
  const { box, text, no } = opened;
  const yes = document.createElement("button");
  yes.type = "button";
  yes.className = "button small";
  yes.textContent = t("Traduzir", "Translate");
  yes.addEventListener("click", () => {
    yes.remove();
    text.textContent = t("Baixando o tradutor…", "Downloading the translator…");
    translatorFor(from, to, (loaded) => {
      text.textContent = `${t("Baixando o tradutor…", "Downloading the translator…")} ${Math.floor(loaded * 100)}%`;
    }).then(() => {
      box.remove();
      void translatePage();
    }, () => {
      text.textContent = t("Não deu para baixar o tradutor. Recarregue a página para tentar de novo.", "The translator could not be downloaded. Reload the page to try again.");
      no.textContent = t("Fechar", "Close");
    });
  });
  no.before(yes);
}

/** Traduz a página à vista. Sem tradutor no navegador, tudo fica no idioma original. */
export async function translatePage(): Promise<void> {
  const mine = ++turn;
  const to = t("pt", "en");
  const parts = partsToTranslate(to);
  if (!parts.length) return;
  if (!("Translator" in globalThis)) {
    explain(to);
    return;
  }
  // Com dois idiomas no site, o que falta traduzir está todo no outro.
  const { from } = parts[0];
  const state = translators.has(`${from}-${to}`)
    ? "available"
    : await Translator.availability({ sourceLanguage: from, targetLanguage: to }).catch(() => "unavailable");
  if (mine !== turn) return;
  if (state === "available") await translate(parts, to, mine);
  else if (state === "downloadable" || state === "downloading") offer(from, to);
  else explain(to);
}

export function setUpTranslation(): void {
  try {
    for (const [key, translated] of JSON.parse(sessionStorage.getItem(MEMORY) ?? "[]") as [string, string][]) known.set(key, translated);
  } catch { /* começa sem nada guardado */ }
}
