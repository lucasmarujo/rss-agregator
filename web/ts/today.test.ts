import assert from "node:assert/strict";
import { test } from "node:test";
import { longDate } from "./today.ts";

test("escreve a data como no alto de um jornal", () => {
  assert.equal(longDate(new Date(2026, 11, 22)), "Terça, 22 de dezembro de 2026");
  assert.equal(longDate(new Date(2027, 1, 6)), "Sábado, 6 de fevereiro de 2027");
});
