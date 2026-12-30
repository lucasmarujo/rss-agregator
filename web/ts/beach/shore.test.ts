import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";
import { drift, parseLayers, soften } from "./shore.ts";

test("lê as quatro camadas da água, sem buraco nem salto", () => {
  for (const [name, columns] of [["wave-pages", 21], ["wave-article", 22]] as const) {
    const layers = parseLayers(readFileSync(new URL(`../../static/img/${name}.svg`, import.meta.url), "utf8"));
    assert.equal(layers.length, 4);
    for (const { edge } of layers) {
      assert.ok(edge.length > 200, `${name}: ${edge.length} linhas`);
      assert.ok(edge.every((x) => Number.isFinite(x) && x >= 0 && x <= columns));
    }
  }
});

test("a beira anda pouco e sem salto", () => {
  for (let time = 0; time < 120; time += 0.1) {
    assert.ok(Math.abs(drift(time, 7, 1)) <= 1.8);
    assert.ok(Math.abs(drift(time + 0.1, 7, 1) - drift(time, 7, 1)) < 0.4);
  }
});

test("o contorno perde os degraus sem sair do lugar", () => {
  const edge = Array.from({ length: 40 }, (_, row) => (row % 2 ? 12 : 8));
  const soft = soften(edge);
  assert.equal(soft.length, edge.length);
  for (const [row, x] of soft.entries()) assert.ok(Math.abs(x - 10) < 0.6 && Math.abs(x - soft[(row + 1) % 40]) < 1);
});
