import { send, submit } from "./api.ts";
import { $ } from "./dom.ts";
import { say } from "./notice.ts";

/** Liga o botão que salva a notícia aberta, ou a tira dos salvos. */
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
}
