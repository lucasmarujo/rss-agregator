import assert from "node:assert/strict";
import { test } from "node:test";
import { ART_HEIGHT } from "./art.ts";
import { DEPTH, depthFor, rideAt, surfingSheet } from "./hermes.ts";
import { flow } from "./sea.ts";
import { STEP_X, STEP_Y } from "./world.ts";

const art = { front: Float32Array.from({ length: ART_HEIGHT }, (_, y) => 70 + (y * STEP_X) / STEP_Y) };
const water = { cell: 6, columns: 240, offsetX: 32, offsetY: 0 };

test("a água anda pouco no fundo e muito perto da beira", () => {
  const reach = (depth: number) => Math.max(...Array.from({ length: 200 }, (_, k) => { const { dx, dy } = flow(k / 10, depth, 80); return Math.hypot(dx, dy); }));
  assert.ok(reach(DEPTH) > 1 && reach(DEPTH) < reach(4));
});

test("Hermes desce sem saltos, sempre na água escura", () => {
  let before = rideAt(0, art, water, 135);
  for (let time = 0.1; time < 20; time += 0.1) {
    const now = rideAt(time, art, water, 135);
    assert.ok(Math.hypot(now.x - before.x, now.y - before.y) <= 4 && now.y >= -20, `em ${time}`);
    const shore = art.front[Math.max(0, Math.min(ART_HEIGHT - 1, Math.round(now.y)))] + water.offsetX;
    if (now.y > 4 && now.y < ART_HEIGHT - 4) assert.ok((now.x - shore) * 0.64 > 38);
    before = now;
  }
});

test("nas telas estreitas ela fica mais perto da beira, e de vez em quando pisca", () => {
  assert.ok(depthFor(98) < depthFor(240));
  const sheets = Array.from({ length: 200 }, (_, k) => surfingSheet(k / 10));
  assert.ok(sheets.includes(4) && sheets.every((sheet) => sheet < 6));
});
