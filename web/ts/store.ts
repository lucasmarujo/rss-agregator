/** Fonte que a pessoa adicionou. Fica neste navegador até o site ter a sua API. */
export interface OwnSource {
  name: string;
  kind: string;
  link: string;
  topics: string[];
  notify: string;
}
type Sources = Record<string, OwnSource>;

const KEY = "sources";
let memory: Sources = {};

function load(): Sources {
  try {
    const text = localStorage.getItem(KEY);
    const saved: unknown = text === null ? null : JSON.parse(text);
    if (saved && typeof saved === "object" && !Array.isArray(saved)) memory = saved as Sources;
  } catch { /* sem armazenamento, vale o que está na memória */ }
  return memory;
}

export const ownSources = (): OwnSource[] => Object.values(load());

export function addSource(source: OwnSource): void {
  const all = load();
  let number = 1;
  // O "n" separa estas das fontes que vêm do servidor.
  while (all[`n${number}`]) number++;
  memory = { ...all, [`n${number}`]: source };
  try { localStorage.setItem(KEY, JSON.stringify(memory)); } catch { /* vale só nesta visita */ }
}
