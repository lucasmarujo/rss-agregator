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

/** O "n" separa o que foi criado aqui do que vem do servidor. */
export const isOwn = (id: string) => /^n\d+$/.test(id);

/** Guarda neste navegador o que mudou em cada item de uma lista. */
export function keep<T extends object>(key: string) {
  type Changes = Record<string, T>;
  let memory: Changes = {};

  function changes(): Changes {
    try {
      const text = localStorage.getItem(key);
      const saved: unknown = text === null ? null : JSON.parse(text);
      if (saved && typeof saved === "object" && !Array.isArray(saved)) memory = saved as Changes;
    } catch { /* sem armazenamento, vale o que está na memória */ }
    return memory;
  }

  function change(id: string, values: T): void {
    const all = changes();
    memory = { ...all, [id]: { ...all[id], ...values } };
    try { localStorage.setItem(key, JSON.stringify(memory)); } catch { /* vale só nesta visita */ }
  }

  /** Devolve o número do item novo. */
  function add(values: T): string {
    const all = changes();
    let number = 1;
    while (all[`n${number}`]) number++;
    change(`n${number}`, values);
    return `n${number}`;
  }

  return { changes, change, add };
}

export const sourceStore = keep<SourceChange>("sources");
