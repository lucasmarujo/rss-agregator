import { $, smoothly } from "./dom.ts";

const root = document.documentElement;

/** Mostra na página o que está valendo. */
function showChoices(): void {
  const form = $<HTMLFormElement>("#settings");
  if (!form) return;
  for (const key of ["style", "mode"] as const) (form.elements.namedItem(key) as RadioNodeList).value = prefs.get(key);
  for (const key of ["images", "newtab"] as const) {
    (form.elements.namedItem(key) as HTMLInputElement).checked = prefs.get(key) === "on";
  }
}
// As escolhas também mudam por outra aba.
new MutationObserver(showChoices).observe(root, { attributeFilter: ["data-style", "data-mode", "data-images", "data-newtab"] });

export function setUpSettings(): void {
  showChoices();
  $("#settings")!.addEventListener("change", (event) => {
    const { name, value, checked } = event.target as HTMLInputElement;
    if (name === "style" || name === "mode") smoothly("look", () => prefs.save(name, value));
    if (name === "images" || name === "newtab") prefs.save(name, checked ? "on" : "off");
  });
}
