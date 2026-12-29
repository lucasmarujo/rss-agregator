import { $, all } from "./dom.ts";
import { matches } from "./text.ts";

/** O texto da notícia, sem os botões dela: senão, buscar "salvar" acharia todas. */
const textOf = (item: HTMLElement) => all(".topic, .kicker, h3, .summary, .meta", item).map((part) => part.textContent).join(" ");

/** Liga o campo do alto, que filtra as notícias de Hoje. Devolve a função que recomeça a busca quando a página muda. */
export function setUpSearch(): () => void {
  const search = $<HTMLInputElement>("#search")!;
  const clear = $("#search-clear")!;

  function update(): void {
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
    clear.hidden = !search.value;
    result.hidden = !searching;
    result.textContent = count === 0 ? "Nada encontrado. Tente outra palavra." : count === 1 ? "1 resultado" : `${count} resultados`;
  }

  search.form!.addEventListener("submit", (event) => event.preventDefault());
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
