import { FILM, FOAM, SAND, SHADE, WATER } from "./art.ts";
import { hash } from "./noise.ts";
import { MARGIN, type World } from "./world.ts";

export interface Palette {
  wet: readonly number[];
  shade: readonly number[];
  /** Quanto a areia da arte precisa clarear para chegar na cor lisa da página. */
  lift: readonly number[];
}

export interface Moment {
  /** Segundos desde o começo. O tempo só anda para a frente, então o ciclo não dá salto. */
  time: number;
  /** Quanto as camadas já desceram com a rolagem, em quadradinhos. */
  sandShift: number;
  seaShift: number;
  /** 0 no alto da página e 1 quando o topo saiu da tela. */
  gone: number;
  pointer: { x: number; y: number; force: number };
  fadeTop: boolean;
}

/** Para onde fica a areia, vista do mar. */
const TO_SAND_X = -0.64;
const TO_SAND_Y = 0.77;
const DRY_TIME = 2.6;

/** A espuma sobe depressa e volta devagar. */
export function swash(time: number, along: number): number {
  const turn = time * 0.95 - along * 0.045;
  return 4.6 * Math.sin(turn + 0.55 * Math.sin(turn)) + 1.6 * Math.sin(time * 1.7 + along * 0.13);
}

export interface Flow { dx: number; dy: number }

/**
 * De onde vem a água de um ponto, em quadradinhos: perto da beira tudo vai e volta junto, e no fundo sobra só o balanço.
 * O desenho anda para o lado oposto. Quem chama muitas vezes passa o mesmo `out`, para não criar um objeto por ponto.
 */
export function flow(time: number, depth: number, along: number, reach = swash(time, along), out: Flow = { dx: 0, dy: 0 }): Flow {
  const pull = reach * (depth < 12 ? 1 : Math.exp((12 - depth) / 20));
  out.dx = -TO_SAND_X * pull;
  out.dy = -TO_SAND_Y * pull;
  if (depth > 0) {
    // A espuma anda inteira; quem ondula é a água aberta.
    const strength = Math.min(1, 0.25 + Math.max(0, depth - 14) / 24);
    const swell = 1.7 * strength * Math.sin(depth * 0.33 + time * 2.1 + 0.8 * Math.sin(along * 0.09));
    const sway = 1.3 * strength * Math.sin(along * 0.27 - time * 1.4 + depth * 0.12);
    out.dx += -TO_SAND_X * swell + 0.77 * sway;
    out.dy += -TO_SAND_Y * swell + 0.64 * sway;
  }
  return out;
}

export class Sea {
  readonly pixels: ImageData;
  private readonly wet: Float32Array;
  private readonly glints: { x: number; y: number; phase: number; rest: number }[] = [];
  private last = 0;

  private readonly world: World;
  private readonly palette: Palette;
  private readonly width: number;
  private readonly height: number;

  constructor(world: World, palette: Palette, width: number, height: number) {
    this.world = world;
    this.palette = palette;
    this.width = width;
    this.height = height;
    this.pixels = new ImageData(width, height);
    this.wet = new Float32Array(width * height);
    for (let y = 1; y < height - 1; y++) {
      for (let x = 1; x < width - 1; x++) {
        const i = (y + MARGIN) * world.width + x + MARGIN;
        if (world.kind[i] === WATER && world.depth[i] > 14 && hash(x, y, 9) < 0.012) {
          this.glints.push({ x, y, phase: hash(x, y, 10) * 9, rest: 2.5 + hash(x, y, 11) * 5 });
        }
      }
    }
  }

  draw(moment: Moment): void {
    const { world, palette, width, height } = this;
    const { time, pointer } = moment;
    const out = this.pixels.data;
    const passed = Math.min(0.5, Math.max(0, time - this.last));
    this.last = time;
    const beat = Math.floor(time * 3);
    const bottom = 9 + moment.gone * 42;
    const moved: Flow = { dx: 0, dy: 0 };

    for (let y = 0; y < height; y++) {
      const sandRow = Math.max(0, y - moment.sandShift + MARGIN) * world.width;
      const seaRow = Math.max(0, y - moment.seaShift + MARGIN);
      for (let x = 0; x < width; x++) {
        const o = (y * width + x) * 4;
        // O fim do topo se desfaz em quadradinhos, até sobrar só o fundo da página.
        const kept = Math.min((height - y) / bottom, moment.fadeTop ? (y + 1) / 7 : 1);
        if (kept < 1 && hash(x, y, 1) > kept) { out[o + 3] = 0; continue; }
        out[o + 3] = 255;

        const here = seaRow * world.width + x + MARGIN;
        const depth = world.depth[here];
        let fromX = x + MARGIN;
        let fromY = seaRow;
        let reach = 0;
        if (depth > -16) {
          const along = world.along[here];
          reach = swash(time, along);
          let { dx, dy } = flow(time, depth, along, reach, moved);
          if (pointer.force > 0.02) {
            const px = x - pointer.x;
            const py = y - pointer.y;
            const distance = Math.hypot(px, py);
            if (distance < 22 && distance > 0) {
              const ring = 2.6 * pointer.force * (1 - distance / 22) * Math.sin(distance * 0.75 - time * 9);
              dx += (px / distance) * ring;
              dy += (py / distance) * ring;
            }
          }
          fromX = Math.min(world.width - 1, Math.max(0, fromX + Math.round(dx)));
          fromY = Math.min(world.height - 1, Math.max(0, fromY + Math.round(dy)));
        }

        const from = fromY * world.width + fromX;
        let kind = world.kind[from];
        const cell = y * width + x;
        const grain = hash(x, y, 2);
        // Na volta, a renda da espuma vai se abrindo.
        if (kind === FOAM && world.depth[from] < 10 && reach < 1 && hash(fromX, fromY, 3) < (1 - reach) * 0.04) kind = FILM;

        if (kind === SAND || kind === FILM) {
          if (kind === FILM) this.wet[cell] = 1;
          else this.wet[cell] = Math.max(0, this.wet[cell] - passed / DRY_TIME);
          // Seca em degraus e por quadradinho, não num esmaecer liso.
          const wet = Math.ceil(Math.max(0, this.wet[cell] - grain * 0.3) * 3) / 3;
          const under = (sandRow + x + MARGIN) * 3;
          for (let c = 0; c < 3; c++) out[o + c] = world.sand[under + c] * (1 - wet) + palette.wet[c] * wet;
          continue;
        }

        this.wet[cell] = 1;
        let r = world.rgb[from * 3];
        let g = world.rgb[from * 3 + 1];
        let b = world.rgb[from * 3 + 2];
        if (kind === WATER) {
          const light = Math.sin(depth * 0.24 + time * 1.5 + 1.4 * Math.sin(world.along[here] * 0.06)) + (grain - 0.5) * 0.35;
          const gain = light > 0.86 ? 1.05 : light > 0.6 ? 1.02 : light < -0.8 ? 0.92 : 1;
          r *= gain; g *= gain; b *= gain;
        } else {
          const flip = hash(fromX, fromY, beat + Math.floor(grain * 7)) < 0.045;
          if (flip && kind === FOAM) [r, g, b] = palette.shade;
          if (flip && kind === SHADE) r = g = b = 255;
        }
        out[o] = r; out[o + 1] = g; out[o + 2] = b;
      }
    }
    this.drawGlints(moment);
  }

  /** Mistura as cores de outro mar do mesmo tamanho: 0 mantém as deste, 1 fica com as do outro. */
  mix(other: Sea, amount: number): void {
    const mine = this.pixels.data;
    const theirs = other.pixels.data;
    for (let i = 0; i < mine.length; i++) mine[i] += (theirs[i] - mine[i]) * amount;
  }

  private drawGlints(moment: Moment): void {
    for (const glint of this.glints) {
      const age = (moment.time + glint.phase) % (glint.rest + 0.5);
      if (age > 0.5) continue;
      const y = glint.y + moment.seaShift;
      this.light(glint.x, y, 1);
      if (age > 0.15 && age < 0.35) {
        this.light(glint.x - 1, y, 0.45); this.light(glint.x + 1, y, 0.45);
        this.light(glint.x, y - 1, 0.45); this.light(glint.x, y + 1, 0.45);
      }
    }
  }

  private light(x: number, y: number, amount: number): void {
    if (x < 0 || y < 0 || x >= this.width || y >= this.height) return;
    const o = (y * this.width + x) * 4;
    for (let c = 0; c < 3; c++) this.pixels.data[o + c] += (255 - this.pixels.data[o + c]) * amount;
  }
}
