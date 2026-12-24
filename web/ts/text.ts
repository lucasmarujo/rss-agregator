/** Tira acentos e maiúsculas, para "negocios" achar "Negócios". */
export const fold = (text: string) => text.normalize("NFD").replace(/\p{M}/gu, "").toLowerCase();

/** Diz se todas as palavras da busca aparecem no texto, em qualquer ordem. */
export function matches(text: string, query: string): boolean {
  const folded = fold(text);
  return fold(query).split(/\s+/).every((word) => folded.includes(word));
}
