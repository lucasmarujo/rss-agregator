import { $, all } from "./dom.ts";
import { t } from "./lang.ts";
import { go } from "./navigate.ts";
import { matches } from "./text.ts";

/** O texto da notícia, traduzido e original, sem os botões dela: senão, buscar "salvar" acharia todas. */
const textOf = (item: HTMLElement) => all(".topic, .kicker, h3, .summary, .meta", item).map((part) => part.textContent)
  .concat(all("[data-original]", item).map((part) => part.dataset.original!)).join(" ");

/** O endereço da página de Busca com o que está no formulário, sem o que ficou vazio. */
function addressOf(form: HTMLFormElement): string {
  const chosen = [...new FormData(form)].map(([name, value]) => [name, String(value).trim()]).filter(([, value]) => value);
  return chosen.length ? `/search?${new URLSearchParams(chosen)}` : "/search";
}

/** Liga a página de Busca. Mudar um filtro já busca de novo. */
export function setUpSearchPage(): void {
  const form = $<HTMLFormElement>("#search-form")!;
  form.addEventListener("submit", (event) => {
    event.preventDefault();
    go(addressOf(form));
  });
  form.addEventListener("change", (event) => {
    const { name } = event.target as HTMLSelectElement;
    if (name !== "q") go(addressOf(form), `#search-form [name="${name}"]`);
  });
}

/** Liga o campo do alto. Em Hoje, ele filtra as notícias enquanto a pessoa escreve. Enter abre a página de Busca. Devolve a função que recomeça a busca quando a página muda. */
export function setUpSearch(): () => void {
  const search = $<HTMLInputElement>("#search")!;
  const clear = $("#search-clear")!;

  function update(): void {
    clear.hidden = !search.value;
    const result = $("#result");
    if (!result) return;
    const searching = search.value.trim() !== "";
    let count = 0;
    for (const item of all(".feed :is(.news, .card)")) {
      // A cópia da manchete só entra na lista durante a busca.
      const found = matches(textOf(item), search.value) && (searching || !item.classList.contains("lead-copy"));
      item.hidden = !found;
      if (found) count += 1;
    }
    for (const block of all(".block")) block.hidden = !block.querySelector("li:not([hidden])");
    document.body.classList.toggle("searching", searching);
    result.hidden = !searching;
    result.textContent = count === 0
      ? t("Nada encontrado. Tente outra palavra.", "Nothing found. Try another word.")
      : count === 1 ? t("1 resultado", "1 result") : t(`${count} resultados`, `${count} results`);
    if (!searching) return;
    const more = document.createElement("a");
    more.href = addressOf(search.form!);
    more.textContent = t("Buscar nos últimos 30 dias", "Search the last 30 days");
    result.append(" ", more);
  }

  search.form!.addEventListener("submit", (event) => {
    event.preventDefault();
    go(addressOf(search.form!));
  });
  search.addEventListener("input", update);
  clear.addEventListener("click", () => {
    search.value = "";
    update();
    search.focus();
  });
  return () => {
    search.value = "";
    update();
  };
}
