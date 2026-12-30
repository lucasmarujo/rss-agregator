import { t } from "./lang.ts";

/** A data por extenso, como no alto de um jornal: "Terça, 22 de dezembro de 2026". */
export function longDate(date: Date): string {
  const text = date.toLocaleDateString(t("pt-BR", "en-US"), { weekday: "long", day: "numeric", month: "long", year: "numeric" });
  return (text[0].toUpperCase() + text.slice(1)).replace("-feira", "");
}
