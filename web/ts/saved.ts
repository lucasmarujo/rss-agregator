import { attempt, send } from "./api.ts";
import { $ } from "./dom.ts";
import { t } from "./lang.ts";
import { refresh } from "./navigate.ts";
import { leaveNotice, showNotice } from "./notice.ts";

const pathOf = (id: string) => `/articles/${id}/saved`;
const chosen = () => $<HTMLInputElement>(".saved-filter :checked")?.value;

/** O filtro em uso, para a lista voltar igual depois de uma mudança. */
let filter: string | undefined;

function reload(focus: string): void {
  filter = chosen();
  refresh(focus);
}

export function setUpSaved(): void {
  const place = $("#saved-notice")!;
  const option = $<HTMLInputElement>(`.saved-filter [value="${filter ?? "all"}"]`);
  if (option) option.checked = true;
  filter = undefined;

  $(".saved-list")?.addEventListener("click", (event) => {
    const button = (event.target as Element).closest(".remove");
    if (!button) return;
    const story = button.closest<HTMLElement>(".news")!;
    const id = story.dataset.id!;
    void attempt(place, async () => {
      await send("DELETE", pathOf(id));
      leaveNotice({ text: `“${$("h2", story)!.textContent}” ${t("saiu dos salvos.", "was removed from saved.")}`, removed: id });
      reload("#saved-notice button");
    });
  });

  showNotice(place, (removed) => void attempt(place, async () => {
    await send("PUT", pathOf(removed));
    reload(`[data-id="${removed}"] .remove`);
  }));
}
