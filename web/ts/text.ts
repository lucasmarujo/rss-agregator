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
