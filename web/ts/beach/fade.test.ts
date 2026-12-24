import assert from "node:assert/strict";
import { test } from "node:test";
import { keptAt } from "./fade.ts";

test("o desenho some aos poucos até a borda, e só onde ela aparece", () => {
  const edges = { top: 0, bottom: 300 };
  assert.equal(keptAt(150, edges), 1);
  assert.equal(keptAt(300, edges), 0);
  assert.equal(keptAt(-1, edges), 0);
  for (let row = 200; row < 300; row++) assert.ok(keptAt(row + 1, edges) <= keptAt(row, edges));
  assert.equal(keptAt(299, { top: 0, bottom: null }), 1);
  assert.equal(keptAt(0, { top: null, bottom: 300 }), 1);
});
