import assert from "node:assert/strict";
import { test } from "node:test";
import { ART_HEIGHT, ART_WIDTH, classify, FILM, FOAM, kindOf, SAND, SHADE, WATER } from "./art.ts";
import { layoutFor } from "./beach.ts";
import { swash } from "./sea.ts";
import { buildWorld, MARGIN, place, plainSand } from "./world.ts";

test("reconhece areia, espuma, sombra e água nos dois modos", () => {
  assert.equal(kindOf(18, 18, 18), SAND);
  assert.equal(kindOf(238, 213, 166), SAND);
  assert.equal(kindOf(250, 252, 255), FOAM);
  assert.equal(kindOf(94, 146, 255), SHADE);
  assert.equal(kindOf(8, 210, 220), WATER);
  assert.equal(kindOf(2, 95, 130), WATER);
});

test("a areia depois da beira vira película molhada", () => {
  const color = new Uint8ClampedArray(ART_WIDTH * ART_HEIGHT * 3).fill(18);
  for (let y = 0; y < ART_HEIGHT; y++) color.fill(255, (y * ART_WIDTH + 100) * 3, (y * ART_WIDTH + 106) * 3);
  const art = classify(color);
  assert.equal(art.kind[50], SAND);
  assert.equal(art.kind[102], FOAM);
  assert.equal(art.kind[150], FILM);
  assert.ok(Math.abs(art.front[40] - 100) < 2);
});

test("qualquer posição cai dentro da arte", () => {
  for (let y = -20; y < 400; y += 3) {
    for (let x = -300; x < 700; x += 7) {
      const [ax, ay] = place(x, y);
      assert.ok(Number.isInteger(ax) && ax >= 0 && ax < ART_WIDTH, `x ${x},${y} -> ${ax}`);
      assert.ok(Number.isInteger(ay) && ay >= 0 && ay < ART_HEIGHT, `y ${x},${y} -> ${ay}`);
    }
  }
});

test("a espuma nunca dá salto entre dois quadros", () => {
  for (let time = 0; time < 600; time += 0.1) {
    assert.ok(Math.abs(swash(time + 0.1, 80) - swash(time, 80)) < 1.2);
  }
});

test("sobra areia entre o texto e a onda", () => {
  for (const [width, height] of [[1101, 620], [1199, 674], [1200, 675], [1440, 810], [1920, 1080], [2560, 1080]]) {
    const text = 602 * Math.min(width / 1440, 1.15);
    const { cell, offsetX } = layoutFor(width, height, text);
    assert.ok((offsetX + 76) * cell > text + 12, `largura ${width}`);
    assert.ok((offsetX + 76 + 21) * cell < width);
  }
  // As abas também ficam longe da espuma, inclusive no Jornal, onde a arte sobe.
  assert.ok((layoutFor(1440, 810, 0, 810, 757).offsetX + 66) * 6 > 757);
  assert.ok((layoutFor(1440, 512, 0, 372, 757).offsetX + 66 + 7) * 6 > 757);
  assert.ok((layoutFor(320, 320, 300).offsetX + 76) * 4 >= 0);
});

/** Areia à esquerda, com uma marca escura, espuma no meio e água à direita. */
function sampleArt() {
  const color = new Uint8ClampedArray(ART_WIDTH * ART_HEIGHT * 3);
  for (let i = 0; i < ART_WIDTH * ART_HEIGHT; i++) {
    const x = i % ART_WIDTH;
    color.set(x < 100 ? [238, 213, 166] : x < 106 ? [255, 255, 255] : [2, 95, 130], i * 3);
  }
  color.set([200, 165, 110], (50 * ART_WIDTH + 40) * 3);
  return classify(color);
}

test("a marca sai da cor da areia e fica anotada à parte", () => {
  const art = sampleArt();
  const { plain, marked } = plainSand(art);
  const spot = 50 * ART_WIDTH + 40;
  assert.equal(marked[spot], 1);
  assert.equal(marked.reduce((sum, value) => sum + value, 0), 1);
  assert.equal(art.color[plain[spot] * 3], 238);
});

test("a cor da água continua por baixo da espuma e da areia", () => {
  const world = buildWorld(sampleArt(), 192, 108, 0, 0, [0, 0, 0]);
  for (let i = 0; i < world.width * world.height; i++) assert.equal(world.rgb[i * 3 + 1], 95);
  assert.ok(Math.abs(world.front[60] - MARGIN - 100) < 2);
});
