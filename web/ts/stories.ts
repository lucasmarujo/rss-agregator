import { attempt, once, send } from "./api.ts";
import { $, all } from "./dom.ts";
import { t } from "./lang.ts";
import { offerUndo, say } from "./notice.ts";
import { MAX_WEIGHT } from "./weight.ts";

/** Liga "Salvar" e "Menos disso", na notícia aberta e nas listas. O recado de cada uma vem logo depois dos botões. */
export function setUpStories(): void {
  for (const actions of all(".story-actions")) {
    const result = actions.nextElementSibling as HTMLElement;
    setUpSave(actions, result);
    const less = $(".less-topic", actions);
    if (less) setUpLess(less, result);
  }
}

/** Salva a notícia, ou a tira dos salvos. */
function setUpSave(actions: HTMLElement, result: HTMLElement): void {
  const button = $(".save-story", actions)!;
  button.addEventListener("click", () => {
    say(result, "");
    const saved = "saved" in actions.dataset;
    void once(button, result, async () => {
      await send(saved ? "DELETE" : "PUT", `/articles/${actions.dataset.id}/saved`);
      actions.toggleAttribute("data-saved", !saved);
      button.textContent = saved ? t("Salvar", "Save") : t("Tirar dos salvos", "Remove from saved");
    });
  });
}

/** "Menos disso" diminui o peso do tema da notícia, e dá para desfazer. */
function setUpLess(button: HTMLElement, result: HTMLElement): void {
  const path = `/topics/${button.dataset.topic}`;
  const name = `“${button.dataset.name}”`;
  button.addEventListener("click", () => {
    // Um recado de cada vez: "Desfazer" de um clique antigo traria de volta um peso que já mudou.
    for (const old of all(".story-actions + .notice")) say(old, "");
    void once(button, result, async () => {
      const { before, weight } = await send("POST", `${path}/less`) as { before: number; weight: number };
      if (weight === before) {
        say(result, t(`${name} já está com o peso mínimo.`, `${name} is already at the lowest weight.`));
        return;
      }
      say(result, t(
        `${name} vai ficar mais abaixo na lista. O peso foi de ${before} para ${weight}, de um máximo de ${MAX_WEIGHT}.`,
        `${name} will move down the list. Its weight went from ${before} to ${weight}, out of a maximum of ${MAX_WEIGHT}.`,
      ));
      offerUndo(result, () => {
        button.focus();
        void attempt(result, async () => {
          await send("PUT", `${path}/weight`, { weight: before });
          say(result, t(`${name} voltou para o peso ${before}.`, `${name} is back to weight ${before}.`));
        });
      });
    });
  });
}
