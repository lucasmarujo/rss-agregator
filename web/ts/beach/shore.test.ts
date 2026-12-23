import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";
import { drift, parseLayers } from "./shore.ts";

test("lê as quatro camadas da água, sem buraco nem salto", () => {
  const layers = parseLayers(readFileSync(new URL("../../static/img/wave-pages.svg", import.meta.url), "utf8"));
  assert.equal(layers.length, 4);
  for (const { edge } of layers) {
    assert.ok(edge.length > 200, `${edge.length} linhas`);
    assert.ok(edge.every((x) => Number.isFinite(x) && x >= 0 && x <= 21));
  }
});

test("a beira anda pouco e sem salto", () => {
  for (let time = 0; time < 120; time += 0.1) {
    assert.ok(Math.abs(drift(time, 7, 1)) <= 1.8);
    assert.ok(Math.abs(drift(time + 0.1, 7, 1) - drift(time, 7, 1)) < 0.4);
  }
});
