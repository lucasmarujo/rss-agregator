import { t } from "./lang.ts";

/** Recado para a próxima lista, como "Tecnoblog saiu da sua lista". */
interface Notice {
  text: string;
  /** O que acabou de sair da lista, para dar para desfazer. */
  removed?: string;
}

let notice: Notice | null = null;

export function say(place: HTMLElement, text: string): void {
  place.textContent = text;
  place.hidden = !text;
}

export function leaveNotice(next: Notice): void {
  notice = next;
}

/** Mostra o recado uma vez só. `undo` recebe o que tinha saído da lista. */
export function showNotice(place: HTMLElement, undo: (removed: string) => void): void {
  say(place, notice?.text ?? "");
  const removed = notice?.removed;
  notice = null;
  if (removed) offerUndo(place, () => undo(removed));
}

/** Põe "Desfazer" depois do recado que está em `place`. */
export function offerUndo(place: HTMLElement, undo: () => void): void {
  const button = document.createElement("button");
  button.type = "button";
  button.textContent = t("Desfazer", "Undo");
  button.addEventListener("click", () => {
    say(place, "");
    undo();
  });
  place.append(button);
}
