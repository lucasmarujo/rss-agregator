/** O idioma da página aberta. Quem escreve é o servidor, a partir da escolha salva. */
const isEnglish = () => globalThis.document?.documentElement.lang === "en";

/** O texto no idioma da página. */
export const t = (portuguese: string, english: string): string => isEnglish() ? english : portuguese;

/** Liga o botão do alto. A página recarrega, e tudo já vem do servidor no outro idioma. */
export function setUpLanguage(): void {
  document.querySelector("#language")!.addEventListener("click", () => {
    prefs.save("lang", isEnglish() ? "pt" : "en");
    location.reload();
  });
}
