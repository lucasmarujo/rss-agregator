import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";
import { ACTS, LOOP, WORKS } from "./acts.ts";
import { actorsAt, stillFrame, type Actor, type Stage } from "./actors.ts";
import { castFor, unitFor, type Style } from "./cast.ts";
import { layoutFor } from "./beach.ts";
import { poseAt, READING_FRAMES, READINGS, readyAt, ROUND } from "./poses.ts";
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

/** Quando os dois já chegaram e começam a ler. */
const readyOf = ([style, width]: (typeof SCENES)[number]) => Math.max(...castFor(style, width).readers.map(({ entrance }) => readyAt(entrance)));
const isReader = ({ sprite }: { sprite: SpriteName }) => sprite === "octo" || sprite === "crab";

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
    for (let frame = 0; frame < readyOf(scene) + LOOP * WORKS; frame++) for (const actor of actorsAt(castFor(scene[0], scene[1]), stage, frame)) use(actor.sprite, actor.sheet);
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

/** Diz se dois personagens não se encostam. */
function areApart(one: Actor, other: Actor): boolean {
  const apart = (from: number, to: number, size: number, more: number) => (from < to ? to - from >= size : from - to >= more);
  return apart(one.x, other.x, SPRITES[one.sprite].width, SPRITES[other.sprite].width) || apart(one.y, other.y, SPRITES[one.sprite].height, SPRITES[other.sprite].height);
}

test("Octo e o caranguejo entram pelo alto, sem salto nem se encostar, e leem ao parar", () => {
  for (const scene of SCENES) {
    const [style, width] = scene;
    const stage = stageFor(...scene);
    const ready = readyOf(scene);
    // A entrada é calma, mas não passa de catorze segundos.
    assert.ok(ready <= 14 * 12, `${scene}: ${ready} quadros`);
    for (const down of [0, 200]) {
      const at = (frame: number) => actorsAt(castFor(style, width), stage, frame, down).filter(isReader).sort((a, b) => a.sprite.localeCompare(b.sprite));
      for (const { sprite, ground } of at(0)) assert.ok(ground + 2 < 0, `${scene}: ${sprite} já aparece no começo`);
      let before = at(0);
      for (let frame = 1; frame <= ready + 20; frame++) {
        const now = at(frame);
        now.forEach((actor, index) => {
          const { x, y } = before[index];
          assert.ok(Math.hypot(actor.x - x, actor.y - y) < 4.5, `${scene}: ${actor.sprite} saltou no quadro ${frame}`);
          assert.ok(actor.x >= 0 && (actor.x + SPRITES[actor.sprite].width) * stage.pixel <= width);
          // O jeito de ler só começa depois de parar.
          if (actor.x !== x || actor.y !== y) assert.ok(before[index].sheet >= 10 && before[index].sheet <= 13, `${scene}: ${actor.sprite} andou lendo`);
        });
        if (now.every(({ ground }) => ground > 0)) assert.ok(areApart(now[0], now[1]), `${scene}: os dois se encostam no quadro ${frame}`);
        before = now;
      }
      assert.ok(before.every(({ sheet }) => sheet < 10));
    }
  }
});

test("Octo e o caranguejo ficam no lugar, inteiros e sem se encostar", () => {
  for (const scene of SCENES) {
    const [style, width] = scene;
    const stage = stageFor(...scene);
    // Também com a página rolada.
    for (const down of [0, 200]) {
      const at = (frame: number) => actorsAt(castFor(style, width), stage, readyOf(scene) + frame, down).filter(isReader);
      const place = (frame: number) => at(frame).map(({ sprite, x, y, ground }) => ({ sprite, x, y, ground }));
      const first = place(0);
      assert.equal(first.length, 2);
      for (const { sprite, x, y, ground } of first) {
        assert.ok(y >= 0 && (ground + 2) * stage.pixel <= stage.height, `${scene}: ${sprite} em y ${y}`);
        assert.ok(x >= 0 && (x + SPRITES[sprite].width) * stage.pixel <= width, `${scene}: ${sprite} em x ${x}`);
      }
      const [one, other] = at(0);
      assert.ok(areApart(one, other), `${scene}: os dois se encostam`);
      for (let frame = 0; frame < ROUND; frame += 7) assert.deepEqual(place(frame), first);
    }
  }
});

test("cada um troca o jeito de ler, e nunca os dois leem do mesmo jeito", () => {
  for (const beats of Object.values(READINGS)) {
    assert.equal(beats.reduce((sum, [frames]) => sum + frames, 0), READING_FRAMES);
    // Nenhum desenho pula rápido demais.
    assert.ok(beats.every(([frames]) => frames >= 2));
  }
  for (let frame = 0; frame < ROUND; frame++) assert.notEqual(poseAt("octo", frame).reading, poseAt("crab", frame).reading);
  assert.notEqual(poseAt("octo", 0).reading, poseAt("octo", READING_FRAMES).reading);
  assert.deepEqual(poseAt("octo", ROUND), poseAt("octo", 0));
  // A cena parada, para quem prefere sem movimento: Octo com o jornal aberto e o caranguejo atrás do dele.
  for (const scene of SCENES) {
    const cast = castFor(scene[0], scene[1]);
    const still = actorsAt(cast, stageFor(...scene), stillFrame(cast)).filter(isReader);
    assert.deepEqual(new Map(still.map(({ sprite, sheet }) => [sprite, sheet])), new Map([["octo", 0], ["crab", 7]] as const), `${scene}`);
  }
});

test("os grupos ficam inteiros na cena e acima da folha", () => {
  for (const scene of SCENES) {
    const [style, width] = scene;
    const cast = castFor(style, width);
    const stage = stageFor(...scene);
    const { pixel } = stage;
    for (let frame = 0; frame < LOOP; frame++) {
      // Metade dos quadros com a página já rolada.
      for (const { sprite, x, y, ground } of actorsAt(cast, stage, frame, frame % 2 ? 20 : 0)) {
        if (isReader({ sprite })) continue;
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
