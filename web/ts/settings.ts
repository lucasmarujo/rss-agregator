import { $, smoothly } from "./dom.ts";

const root = document.documentElement;

/** Mostra na página o que está valendo. */
function showChoices(): void {
  const form = $<HTMLFormElement>("#settings");
  if (!form) return;
  (form.elements.namedItem("mode") as RadioNodeList).value = prefs.get("mode");
  for (const key of ["images", "newtab"] as const) {
    (form.elements.namedItem(key) as HTMLInputElement).checked = prefs.get(key) === "on";
  }
}
// As escolhas também mudam por outra aba.
new MutationObserver(showChoices).observe(root, { attributeFilter: ["data-mode", "data-images", "data-newtab"] });

export function setUpSettings(): void {
  showChoices();
  $("#settings")!.addEventListener("change", (event) => {
    const { name, value, checked } = event.target as HTMLInputElement;
    if (name === "mode") smoothly("look", () => prefs.save("mode", value));
    if (name === "images" || name === "newtab") prefs.save(name, checked ? "on" : "off");
  });
}
