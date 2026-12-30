import { $, smoothly } from "./dom.ts";

/** Troca de página sem recarregar: busca o HTML da outra página e troca só o que muda. */
const pages = new Map<string, Promise<Document>>();
/** Por quanto tempo uma página buscada ainda serve: um minuto, que é o ritmo da coleta. */
const FRESH = 60_000;
const scrolls = new Map<number, number>();
let showPage: () => void = () => {};
/** O endereço sem o site. A busca muda só o que vem depois do "?". */
const addressOf = (url: URL | Location | HTMLAnchorElement) => url.pathname + url.search;
let path = addressOf(location);
/** Para onde o último clique leva. */
let goal = path;
let place: number = history.state?.place ?? 0;
let turn = 0;

function fetchPage(url: string): Promise<Document> {
  let page = pages.get(url);
  if (!page) {
    page = fetch(url, { headers: { Accept: "text/html" } }).then(async (response) => {
      if (!response.headers.get("Content-Type")?.startsWith("text/html")) throw new Error("não é uma página");
      return new DOMParser().parseFromString(await response.text(), "text/html");
    });
    page.catch(() => pages.delete(url));
    pages.set(url, page);
    const saved = page;
    setTimeout(() => { if (pages.get(url) === saved) pages.delete(url); }, FRESH);
  }
  return page;
}

/** Esquece as páginas já buscadas, porque o que elas mostram mudou. */
export const forget = () => pages.clear();

async function open(url: URL, scroll: number, save: () => void, focus = "main h1"): Promise<void> {
  const mine = ++turn;
  goal = addressOf(url);
  let next: Document;
  try {
    next = await fetchPage(goal);
  } catch {
    location.href = url.href;
    return;
  }
  // Outro clique veio depois deste.
  if (mine !== turn) return;

  // O idioma mudou em outra aba. O alto da página também precisa mudar, então ela abre inteira.
  if (next.documentElement.lang !== document.documentElement.lang) {
    location.href = url.href;
    return;
  }

  const toHome = next.body.classList.contains("home");
  const fromHome = document.body.classList.contains("home");
  // A onda só cobre a tela na Orla. No Jornal, ela já está no topo de todas as páginas.
  const still = toHome === fromHome || document.documentElement.dataset.style === "jornal";
  smoothly(still ? "page" : toHome ? "wave-out" : "wave-in", () => {
    save();
    path = addressOf(url);
    document.title = next.title;
    document.body.className = next.body.className;
    $(".menu")!.replaceWith(document.importNode(next.querySelector(".menu")!, true));
    $("main")!.replaceWith(document.importNode(next.querySelector("main")!, true));
    showPage();
    scrollTo({ top: scroll, behavior: "instant" });
    ($(focus) ?? $("main h1"))?.focus({ preventScroll: true });
  });
}

/** Vai para outra página. `focus` diz o que fica com o foco do teclado. */
export function go(address: string, focus?: string): void {
  const url = new URL(address, location.href);
  scrolls.set(place, scrollY);
  void open(url, 0, () => {
    place += 1;
    history.pushState({ place }, "", url);
  }, focus);
}

/** Mostra de novo a página aberta, com o que está salvo agora, sem sair do lugar. `focus` diz o que fica com o foco do teclado. */
export function refresh(focus?: string): void {
  void open(new URL(location.href), scrollY, () => {}, focus);
}

export function setUpNavigation(show: () => void): void {
  showPage = show;
  history.scrollRestoration = "manual";
  history.replaceState({ place }, "");
  // Ao sair do site ou recarregar, quem lembra a rolagem é o navegador.
  addEventListener("pagehide", () => { history.scrollRestoration = "auto"; });
  addEventListener("pageshow", () => { history.scrollRestoration = "manual"; });

  const inside = (event: Event): HTMLAnchorElement | null => {
    const link = (event.target as Element).closest?.<HTMLAnchorElement>("a[href]");
    return link && link.origin === location.origin && !link.target && !link.hash && !link.pathname.startsWith("/static/") ? link : null;
  };
  document.addEventListener("click", (event) => {
    // Os links para as fontes abrem onde o leitor escolheu.
    const outside = (event.target as Element).closest?.<HTMLAnchorElement>("a[href]");
    if (outside && outside.origin !== location.origin) outside.target = prefs.get("newtab") === "on" ? "_blank" : "_self";
    const link = inside(event);
    if (!link || event.defaultPrevented || event.button !== 0 || event.ctrlKey || event.metaKey || event.shiftKey || event.altKey) return;
    event.preventDefault();
    if (addressOf(link) !== goal) go(link.href);
  });
  // Começa a buscar quando o mouse chega, e a troca fica imediata.
  document.addEventListener("pointerover", (event) => {
    const link = inside(event);
    if (link) void fetchPage(addressOf(link)).catch(() => {});
  });
  addEventListener("popstate", (event) => {
    if (addressOf(location) === path) return;
    scrolls.set(place, scrollY);
    const next: number = event.state?.place ?? 0;
    void open(new URL(location.href), scrolls.get(next) ?? 0, () => { place = next; });
  });
}
