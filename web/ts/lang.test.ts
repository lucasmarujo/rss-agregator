import assert from "node:assert/strict";
import { test } from "node:test";
import { t } from "./lang.ts";
import { longDate } from "./today.ts";

test("os textos seguem o idioma da página", () => {
  Object.assign(globalThis, { document: { documentElement: { lang: "pt-BR" } } });
  assert.equal(t("Salvar", "Save"), "Salvar");
  document.documentElement.lang = "en";
  assert.equal(t("Salvar", "Save"), "Save");
  assert.equal(longDate(new Date(2026, 11, 22)), "Tuesday, December 22, 2026");
});
