import assert from "node:assert/strict";
import { test } from "node:test";
import { clampWeight } from "./weight.ts";

test("o peso fica entre 0 e 40", () => {
  assert.deepEqual([-2, 0, 30, 42, 12.4, Number.NaN].map(clampWeight), [0, 0, 30, 40, 12, 0]);
});
