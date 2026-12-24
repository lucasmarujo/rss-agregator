import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";
import { ART_HEIGHT, ART_WIDTH, classify, FILM, FOAM, kindOf, SAND, SHADE, WATER } from "./art.ts";
import { layoutFor } from "./beach.ts";
import { parseSprite, poseAt } from "./octopus.ts";
import { swash } from "./sea.ts";
import { place } from "./world.ts";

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

test("o polvo não cobre o texto nem sai da tela", () => {
  for (const [width, height] of [[1101, 620], [1199, 674], [1200, 675], [1440, 810], [1920, 1080], [2560, 1080]]) {
    const text = 602 * Math.min(width / 1440, 1.15);
    const { cell, offsetX } = layoutFor(width, height, text);
    assert.ok((offsetX + 76) * cell > text + 12, `largura ${width}`);
    assert.ok((offsetX + 76 + 21) * cell < width);
  }
  assert.ok((layoutFor(320, 320, 300).offsetX + 76) * 4 >= 0);
});

test("no Jornal, o polvo fica entre o menu e a folha", () => {
  for (const [width, height, floor] of [[1440, 480, 340], [1920, 640, 453], [2560, 853, 604], [1101, 367, 260], [390, 324, 282]]) {
    const { cell, offsetX, offsetY } = layoutFor(width, height, 0, floor);
    assert.ok((offsetY + 43 + 17.5) * cell <= floor, `largura ${width}`);
    assert.ok((offsetY + 43) * cell >= (width > 1100 ? 72 : 0), `largura ${width}`);
    assert.ok((offsetX + 76) * cell >= 0 && (offsetX + 97) * cell < width);
  }
});

test("lê o polvo e ele pisca e vira a página", () => {
  const sprite = parseSprite(readFileSync(new URL("../../static/img/octopus-reading.svg", import.meta.url), "utf8"));
  assert.equal(sprite.length, 34);
  assert.equal(sprite[12][16], "#17171B");
  const poses = Array.from({ length: 400 }, (_, i) => poseAt(i / 10));
  for (const check of [(p: typeof poses[0]) => p.blink, (p: typeof poses[0]) => p.page !== null, (p: typeof poses[0]) => p.leftArm === 1]) {
    assert.ok(poses.some(check) && !poses.every(check));
  }
});
