export const $ = <T extends HTMLElement = HTMLElement>(selector: string, within: ParentNode = document) => within.querySelector<T>(selector);
export const calm = matchMedia("(prefers-reduced-motion: reduce)");

let current: ViewTransition | null = null;

/** Troca o conteúdo com uma passagem suave, quando o navegador sabe fazer. Uma troca nova encerra a anterior. */
export function smoothly(change: () => void): void {
  current?.skipTransition();
  if (!("startViewTransition" in document) || calm.matches || document.hidden) {
    change();
    return;
  }
  const transition = document.startViewTransition(change);
  current = transition;
  transition.ready.catch(() => { /* interrompida por outra troca */ });
  transition.finished.catch(() => {}).finally(() => {
    if (current === transition) current = null;
  });
}
