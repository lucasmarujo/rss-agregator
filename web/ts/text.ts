/** Tira acentos e maiúsculas, para "negocios" achar "Negócios". */
export const fold = (text: string) => text.normalize("NFD").replace(/\p{M}/gu, "").toLowerCase();

/** Diz se todas as palavras da busca aparecem no texto, em qualquer ordem. */
export function matches(text: string, query: string): boolean {
  const folded = fold(text);
  return fold(query).split(/\s+/).every((word) => folded.includes(word));
}

/** Separa por vírgulas o que a pessoa digitou, sem espaços sobrando nem palavras repetidas. */
export function splitKeywords(text: string): string[] {
  const found = new Map<string, string>();
  for (const word of text.split(",").map((part) => part.trim().replace(/\s+/g, " "))) {
    if (word && !found.has(fold(word))) found.set(fold(word), word);
  }
  return [...found.values()];
}

const PORTUGUESE = new Set("a ao aos as com como da das de do dos e em é foi mais na nas no nos não o os ou para pela pelo por que se sem seu sua são um uma".split(" "));
const ENGLISH = new Set("a an and are as at by for from has how in into is it its new now of on or that the this to was what why will with you your".split(" "));

/** O idioma de um texto, pelas palavras mais comuns. As fontes escrevem em inglês ou em português. */
export function languageOf(text: string): "pt" | "en" {
  let score = (text.match(/[ãõç]|[áéíóúâêô]/gi) ?? []).length;
  for (const word of text.toLowerCase().match(/\p{L}+/gu) ?? []) {
    score += Number(PORTUGUESE.has(word)) - Number(ENGLISH.has(word));
  }
  return score > 0 ? "pt" : "en";
}
