/** O que a pessoa mudou numa fonte, ou a fonte inteira que ela adicionou. Fica neste navegador até o site ter a sua API. */
export interface SourceChange {
  name?: string;
  kind?: string;
  link?: string;
  topics?: string[];
  notify?: string;
  shorts?: boolean;
  lives?: boolean;
  paused?: boolean;
  /** Fora da lista. Os dados ficam, para dar para desfazer. */
  removed?: boolean;
}
export type Changes = Record<string, SourceChange>;

const KEY = "sources";
let memory: Changes = {};

/** O "n" separa as fontes adicionadas aqui das que vêm do servidor. */
export const isOwn = (id: string) => /^n\d+$/.test(id);

export function changes(): Changes {
  try {
    const text = localStorage.getItem(KEY);
    const saved: unknown = text === null ? null : JSON.parse(text);
    if (saved && typeof saved === "object" && !Array.isArray(saved)) memory = saved as Changes;
  } catch { /* sem armazenamento, vale o que está na memória */ }
  return memory;
}

export function change(id: string, values: SourceChange): void {
  const all = changes();
  memory = { ...all, [id]: { ...all[id], ...values } };
  try { localStorage.setItem(KEY, JSON.stringify(memory)); } catch { /* vale só nesta visita */ }
}

export function add(values: SourceChange): void {
  const all = changes();
  let number = 1;
  while (all[`n${number}`]) number++;
  change(`n${number}`, values);
}
