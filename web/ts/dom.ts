export const $ = <T extends HTMLElement = HTMLElement>(selector: string, within: ParentNode = document) => within.querySelector<T>(selector);
export const all = <T extends HTMLElement = HTMLElement>(selector: string, within: ParentNode = document) => [...within.querySelectorAll<T>(selector)];
export const calm = matchMedia("(prefers-reduced-motion: reduce)");

/** Como a passagem deve ser animada. Cada valor tem sua regra em `transitions.css`. */
export type Move = "page" | "wave-in" | "wave-out" | "look";

let current: ViewTransition | null = null;

/** Troca o conteúdo com uma passagem suave, quando o navegador sabe fazer. Uma troca nova encerra a anterior. */
export function smoothly(move: Move, change: () => void): void {
  const root = document.documentElement;
  current?.skipTransition();
  if (!("startViewTransition" in document) || calm.matches || document.hidden) {
    change();
    return;
  }
  root.dataset.move = move;
  const transition = document.startViewTransition(change);
  current = transition;
  transition.ready.catch(() => { /* interrompida por outra troca */ });
  transition.finished.catch(() => {}).finally(() => {
    if (current !== transition) return;
    current = null;
    delete root.dataset.move;
  });
}
