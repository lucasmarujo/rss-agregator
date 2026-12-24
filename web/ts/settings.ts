import { $, smoothly } from "./dom.ts";

const root = document.documentElement;

/** Marca a opção que está valendo. */
function showMode(): void {
  const form = $<HTMLFormElement>("#settings");
  if (form) (form.elements.namedItem("mode") as RadioNodeList).value = root.dataset.mode!;
}
// O modo também muda por outra aba.
new MutationObserver(showMode).observe(root, { attributeFilter: ["data-mode"] });

export function setUpSettings(): void {
  showMode();
  $("#settings")!.addEventListener("change", (event) => {
    const { name, value } = event.target as HTMLInputElement;
    if (name === "mode") smoothly("look", () => prefs.save("mode", value));
  });
}
