import { attempt, once, send, submit } from "./api.ts";
import { $ } from "./dom.ts";
import { offerUndo, say } from "./notice.ts";
import { MAX_WEIGHT } from "./weight.ts";

/** Liga os botões da notícia aberta: salvar, ou tirar dos salvos, e "Menos disso". */
export function setUpArticle(): void {
  const form = $<HTMLFormElement>("#save-story")!;
  const button = $('[type="submit"]', form)!;
  const result = $("#save-result")!;
  form.addEventListener("submit", (event) => {
    event.preventDefault();
    say(result, "");
    const saved = "saved" in form.dataset;
    void submit(form, result, async () => {
      await send(saved ? "DELETE" : "PUT", `/articles/${form.dataset.id}/saved`);
      form.toggleAttribute("data-saved", !saved);
      button.textContent = saved ? "Salvar" : "Tirar dos salvos";
    });
  });
  const less = $("#less");
  if (less) setUpLess(less, result);
}

/** "Menos disso" diminui o peso do tema da notícia, e dá para desfazer. */
function setUpLess(button: HTMLElement, result: HTMLElement): void {
  const path = `/topics/${button.dataset.topic}`;
  const name = `“${button.dataset.name}”`;
  button.addEventListener("click", () => {
    say(result, "");
    void once(button, result, async () => {
      const { before, weight } = await send("POST", `${path}/less`) as { before: number; weight: number };
      if (weight === before) {
        say(result, `${name} já está com o peso mínimo.`);
        return;
      }
      say(result, `${name} vai ficar mais abaixo na lista. O peso foi de ${before} para ${weight}, de um máximo de ${MAX_WEIGHT}.`);
      offerUndo(result, () => {
        button.focus();
        void attempt(result, async () => {
          await send("PUT", `${path}/weight`, { weight: before });
          say(result, `${name} voltou para o peso ${before}.`);
        });
      });
    });
  });
}
