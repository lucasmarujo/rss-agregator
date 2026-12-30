import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";
import { ACTS, LOOP, WORKS } from "./acts.ts";
import { actorsAt, type Stage } from "./actors.ts";
import { castFor, unitFor, type Style } from "./cast.ts";
import { layoutFor } from "./beach.ts";
import { onStage, REST, roundTrip, TURN, walked } from "./route.ts";
import { sheetOf, SPRITES, type SpriteName } from "./sprites.ts";

/** Os tamanhos de cena que o CSS produz: largura, altura, até onde ela aparece e a altura da janela, quando ela é baixa. */
const SCENES: [Style, number, number, number, number?][] = [
  ["orla", 1906, 904, 904, 904], ["orla", 1536, 730, 730, 730], ["orla", 1366, 625, 625, 625], ["orla", 1101, 605, 605, 560],
  ["orla", 1101, 620, 620], ["orla", 1440, 810, 810], ["orla", 1920, 1080, 1080], ["orla", 2560, 1080, 1080],
  ["orla", 1100, 458, 458], ["orla", 820, 342, 342], ["orla", 390, 320, 320], ["orla", 320, 320, 320],
  ["jornal", 1101, 391, 284], ["jornal", 1440, 512, 372], ["jornal", 1920, 627, 440], ["jornal", 2560, 689, 440],
  ["jornal", 1100, 464, 403], ["jornal", 820, 346, 301], ["jornal", 390, 324, 282], ["jornal", 320, 324, 282],
];

function stageFor(style: Style, width: number, height: number, floor: number, screen = 2000): Stage {
  const wide = style === "orla" && width > 1100;
  const full = unitFor(width);
  // As mesmas contas de orla.css.
  const t = wide ? Math.min(full, Math.max(0.78, (screen - 120) / 622)) : full;
  const rise = wide ? Math.max(0, 190 * t - Math.max(104, Math.min(190 * t, screen - 16 - 622 * t))) : 0;
  // Onde as abas terminam, pelas contas de header.css.
  const menuRight = 72 * full + 567 + 237 * Math.max(0, Math.min(1, (width - 1280) / 320));
  const { cell, offsetX } = layoutFor(width, height, wide ? 72 * full + 530 * t : 0, floor, width > 1100 ? menuRight : 0);
  return { width, height: floor, shore: offsetX * cell, pixel: castFor(style, width).pixel(t), rise, indent: 72 * (full - t) };
}

/** Tamanho de um PNG, lido do cabeçalho dele. */
function sizeOf(name: string): [number, number] {
  const file = readFileSync(new URL(`../../static/img/beach/${name}.png`, import.meta.url));
  return [file.readUInt32BE(16), file.readUInt32BE(20)];
}

test("todo quadro usado existe na folha do personagem", () => {
  const used = new Map<SpriteName, number>();
  const use = (sprite: SpriteName, sheet: number) => used.set(sprite, Math.max(sheet, used.get(sprite) ?? 0));
  for (const { sprite, steps } of Object.values(ACTS).flat()) for (const step of steps) use(sprite, step[1]);
  for (const scene of SCENES) {
    const stage = stageFor(...scene);
    for (let frame = 0; frame < LOOP * WORKS; frame++) for (const actor of actorsAt(castFor(scene[0], scene[1]), stage, frame)) use(actor.sprite, actor.sheet);
  }
  assert.equal(used.size, Object.keys(SPRITES).length);
  for (const [sprite, last] of used) {
    for (const mode of ["light", "dark"] as const) {
      const [width, height] = sizeOf(sheetOf(sprite, mode));
      assert.equal(height, SPRITES[sprite].height, sprite);
      assert.ok(width >= (last + 1) * SPRITES[sprite].width, `${sprite} não tem o quadro ${last}`);
    }
  }
});

test("Octo e o caranguejo entram pelo alto, param, viram e saem por onde entraram, sem salto nem passar da borda", () => {
  for (const scene of SCENES) {
    const [style, width] = scene;
    const cast = castFor(style, width);
    const stage = stageFor(...scene);
    for (const sprite of ["octo", "crab"] as const) {
      const at = (frame: number, down = 0) => actorsAt(cast, stage, frame, down).find((actor) => actor.sprite === sprite)!;
      const trip = roundTrip(cast);
      const { late } = cast.routes.find((route) => route.sprite === sprite)!;
      const time = (frame: number) => at(frame + late);
      const xs = new Set<number>();
      for (let frame = 0; frame < trip; frame += 0.5) {
        const { x, y, ground } = at(frame);
        xs.add(x);
        assert.ok((ground + 2) * stage.pixel <= stage.height, `${scene}: ${sprite} em y ${y}`);
        assert.ok(x >= 0 && (x + SPRITES[sprite].width) * stage.pixel <= width, `${scene}: ${sprite} em x ${x}`);
        assert.ok((at(frame, 200).ground + 2) * stage.pixel <= stage.height, `${scene}: ${sprite} passa da borda na rolagem`);
        const next = at(frame + 0.5);
        assert.ok(Math.hypot(next.x - x, next.y - y) < 1, `${scene}: ${sprite} saltou`);
      }
      assert.ok(xs.size > 50);
      assert.deepEqual(at(trip), at(0));
      // Fora da cena no começo e no fim, mesmo com a página rolada, e a volta passa pelos mesmos pontos da ida.
      for (const down of [0, 200]) {
        for (const frame of [0, onStage(cast.walk), trip - 1]) assert.ok(at(frame + late, down).ground < -2, `${scene}: ${sprite} aparece no alto`);
      }
      const stop = cast.walk + REST + TURN;
      for (let frame = 0; frame < cast.walk; frame++) {
        const [down, up] = [time(cast.walk - frame), time(stop + frame)];
        assert.ok(Math.hypot(down.x - up.x, down.y - up.y) < 0.001, `${scene}: ${sprite} volta por outro caminho`);
      }
      // Desce de frente e sobe de costas.
      const turned = sprite === "octo" ? 18 : 12;
      assert.ok(time(cast.walk / 2).sheet < turned && time(stop + 5).sheet >= turned + 3);
    }
  }
});

test("a caminhada começa e termina devagar", () => {
  assert.deepEqual([walked(0), walked(0.5), walked(1)], [0, 0.5, 1]);
  for (let part = 0; part < 1; part += 0.01) assert.ok(walked(part + 0.01) > walked(part));
  assert.ok(walked(0.05) < 0.01 && walked(0.95) > 0.99);
});

test("Octo e o caranguejo nunca se encostam", () => {
  for (const scene of SCENES) {
    const cast = castFor(scene[0], scene[1]);
    const stage = stageFor(...scene);
    for (let frame = 0; frame < roundTrip(cast); frame++) {
      const actors = actorsAt(cast, stage, frame);
      const octo = actors.find((actor) => actor.sprite === "octo");
      const crab = actors.find((actor) => actor.sprite === "crab");
      // Fora da cena, um pode estar no lugar do outro.
      if (!octo || !crab || octo.ground < -2 || crab.ground < -2) continue;
      const apart = Math.abs(octo.x + 25 - crab.x - 22) > 38 || Math.abs(octo.ground - crab.ground) > 28;
      assert.ok(apart, `${scene}, quadro ${frame}`);
    }
  }
});

test("quem não anda fica inteiro na cena, e acima da folha", () => {
  for (const scene of SCENES) {
    const [style, width] = scene;
    const cast = castFor(style, width);
    const stage = stageFor(...scene);
    const { pixel } = stage;
    for (let frame = 0; frame < LOOP; frame++) {
      // Metade dos quadros com a página já rolada.
      for (const { sprite, x, y, ground } of actorsAt(cast, stage, frame, frame % 2 ? 20 : 0)) {
        if (sprite === "octo" || sprite === "crab") continue;
        assert.ok(x >= 0 && (x + SPRITES[sprite].width) * pixel <= width, `${scene}: ${sprite} em x ${x}`);
        assert.ok((ground + 2) * pixel <= stage.height, `${scene}: ${sprite} com o chão em ${ground}`);
        // No Jornal largo, as abas terminam em 92px.
        if (style === "jornal" && width > 1100) assert.ok(y * pixel >= 92, `${scene}: ${sprite} atrás das abas`);
      }
    }
  }
});

test("a bola parada só sobe com um Dot do lado, que depois volta para o lugar", () => {
  const stage = stageFor("orla", 1440, 810, 810);
  const at = (frame: number, sprite: SpriteName) => actorsAt(castFor("orla", 1440), stage, frame).find((actor) => actor.sprite === sprite)!;
  let rise = 1;
  while (at(rise, "ball").y >= at(0, "ball").y) rise++;
  const ball = at(rise - 1, "ball");
  const heart = at(rise - 1, "dot-heart");
  // O coração tem 3 pixels vazios de cada lado.
  assert.ok(Math.abs(heart.x + 3 - (ball.x + SPRITES.ball.width)) <= 3 && Math.abs(heart.ground - ball.ground) <= 2);
  assert.deepEqual([at(131, "dot-heart").x, at(131, "dot-heart").ground], [at(0, "dot-heart").x, at(0, "dot-heart").ground]);
});

test("os Grok bots mudam de construção a cada volta e só trocam no monte de areia", () => {
  const stage = stageFor("orla", 1440, 810, 810);
  const sheet = (frame: number) => actorsAt(castFor("orla", 1440), stage, frame).find((actor) => actor.sprite === "sand")!.sheet;
  assert.deepEqual([0, 1, 2, 3, 4].map((loop) => sheet(loop * LOOP)), [0, 4, 8, 12, 0]);
  for (let frame = 1; frame < LOOP * WORKS; frame++) {
    if (Math.floor(sheet(frame) / 4) !== Math.floor(sheet(frame - 1) / 4)) assert.equal(sheet(frame) % 4, 2);
  }
});

test("telas menores têm menos personagens", () => {
  const count = (style: Style, width: number) => castFor(style, width).groups.reduce((sum, { act }) => sum + ACTS[act].length, 0);
  for (const style of ["orla", "jornal"] as const) {
    assert.ok(count(style, 390) < count(style, 820) && count(style, 820) < count(style, 1440));
  }
});
