/** O idioma da página aberta. Quem escreve é o servidor, a partir da escolha salva. */
const isEnglish = () => globalThis.document?.documentElement.lang === "en";

/** O texto no idioma da página. */
export const t = (portuguese: string, english: string): string => isEnglish() ? english : portuguese;

/** Entre o globo e as opções, e entre as opções e a borda da tela, em pixels. */
const GAP = 8;

/** Liga o globo do alto. Na troca, a página recarrega, e tudo já vem do servidor no outro idioma. */
export function setUpLanguage(): void {
  const globe = document.querySelector<HTMLElement>("#language")!;
  const options = document.querySelector<HTMLElement>("#languages")!;
  options.addEventListener("toggle", () => {
    if (!options.matches(":popover-open")) return;
    const at = globe.getBoundingClientRect();
    const { width, height } = options.getBoundingClientRect();
    const edge = document.documentElement.clientWidth - GAP;
    const below = at.bottom + GAP + height <= innerHeight;
    options.style.left = `${Math.max(GAP, Math.min(at.right, edge) - width) + scrollX}px`;
    options.style.top = `${(below ? at.bottom + GAP : at.top - GAP - height) + scrollY}px`;
  });
  options.addEventListener("click", (event) => {
    const chosen = (event.target as Element).closest("button")?.value;
    if (!chosen) return;
    options.hidePopover();
    if (chosen === (isEnglish() ? "en" : "pt")) return;
    prefs.save("lang", chosen);
    location.reload();
  });
}
