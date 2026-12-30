import { ART_HEIGHT, ART_WIDTH, SAND, WATER, type Art } from "./art.ts";

/** Folga em volta da tela, para a água poder buscar quadradinhos de fora dela. */
export const MARGIN = 16;
/** Andando isto na diagonal, o desenho da beira se encaixa nele mesmo. */
export const STEP_X = 40;
export const STEP_Y = 33;
/** Quanto a beira anda para o lado a cada linha, no alto da arte. */
const TOP_SLOPE = 0.85;

/** A praia do tamanho da tela, em quadradinhos, com a arte no meio e o resto continuado a partir dela. */
export interface World {
  width: number;
  height: number;
  /** Cor da água. Debaixo da espuma e da areia, ela continua a da água mais próxima. */
  rgb: Uint8ClampedArray;
  kind: Uint8Array;
  /** Areia seca, que existe também debaixo da água: a cor lisa e, no quarto número, se ali há uma marca. */
  sand: Uint8ClampedArray;
  /** Coluna da beira em cada linha. */
  front: Float32Array;
  /** Onde a arte começa. */
  offset: readonly [number, number];
}

/** Vai e volta entre 0 e size, para o desenho continuar espelhado, sem emenda. */
const bounce = (value: number, size: number) => size - Math.abs((value % (size * 2)) - size);

/** Leva qualquer posição para uma posição dentro da arte. */
export function place(x: number, y: number): [number, number] {
  if (y < 0) {
    x += Math.round(-y * TOP_SLOPE * 2);
    y = -y;
  }
  while (y >= ART_HEIGHT) {
    x -= STEP_X;
    y -= STEP_Y;
  }
  if (x >= ART_WIDTH) {
    // Volta para dentro da arte seguindo a inclinação da onda, para as faixas de cor continuarem.
    const past = x - ART_WIDTH + 1;
    const inside = bounce(past, 26);
    x = ART_WIDTH - 1 - inside;
    y = Math.round(y - (past + inside) * (STEP_Y / STEP_X));
    if (y < 0) y = bounce(-y, 18);
  }
  if (x < 0) x = (-x - 1) % 60;
  return [x, y];
}

export function frontAt(art: Art, y: number): number {
  if (y < 0) return art.front[-y] + y * TOP_SLOPE * 2;
  let shift = 0;
  while (y >= ART_HEIGHT) { y -= STEP_Y; shift += STEP_X; }
  return art.front[y] + shift;
}

export function buildWorld(art: Art, width: number, height: number, offsetX: number, offsetY: number, lift: readonly number[]): World {
  const w = width + MARGIN * 2;
  const h = height + MARGIN * 2;
  const world: World = {
    width: w, height: h,
    rgb: new Uint8ClampedArray(w * h * 3), sand: new Uint8ClampedArray(w * h * 4),
    kind: new Uint8Array(w * h), front: new Float32Array(h), offset: [offsetX, offsetY],
  };
  const { plain, marked } = plainSand(art);
  for (let row = 0; row < h; row++) {
    const y = row - MARGIN - offsetY;
    world.front[row] = frontAt(art, y) + offsetX + MARGIN;
    for (let column = 0; column < w; column++) {
      const x = column - MARGIN - offsetX;
      const i = row * w + column;
      const [ax, ay] = place(x, y);
      const a = ay * ART_WIDTH + ax;
      const kind = art.kind[a];
      // Onde a arte só tem água, a areia vem do canto esquerdo dela.
      const under = kind === SAND ? a : ay * ART_WIDTH + (((x % 58) + 58) % 58);
      world.kind[i] = kind;
      for (let c = 0; c < 3; c++) {
        world.rgb[i * 3 + c] = art.color[a * 3 + c];
        world.sand[i * 4 + c] = art.color[plain[under] * 3 + c] + lift[c];
      }
      world.sand[i * 4 + 3] = marked[under] * 255;
    }
  }
  spreadWater(world);
  return world;
}

/** Quanto a cor precisa fugir da areia em volta para ser uma marca. */
const MARK = 12;

/** Separa as marcas da areia. A cor lisa de cada ponto é a do meio entre as vizinhas, então uma marca pequena nunca ganha. */
export function plainSand({ color, kind }: Pick<Art, "color" | "kind">): { plain: Uint32Array; marked: Uint8Array } {
  const plain = new Uint32Array(kind.length);
  const marked = new Uint8Array(kind.length);
  const light = (i: number) => color[i * 3] + color[i * 3 + 1] + color[i * 3 + 2];
  for (let i = 0; i < kind.length; i++) {
    plain[i] = i;
    if (kind[i] !== SAND) continue;
    const [x, y] = [i % ART_WIDTH, Math.floor(i / ART_WIDTH)];
    const near: number[] = [];
    for (let dy = -4; dy <= 4; dy += 4) {
      for (let dx = -4; dx <= 4; dx += 4) {
        const j = (y + dy) * ART_WIDTH + x + dx;
        if (x + dx >= 0 && x + dx < ART_WIDTH && kind[j] === SAND) near.push(j);
      }
    }
    near.sort((a, b) => light(a) - light(b));
    plain[i] = near[near.length >> 1];
    marked[i] = Math.abs(light(i) - light(plain[i])) > MARK * 3 ? 1 : 0;
  }
  return { plain, marked };
}

/** Leva a cor da água para onde não há água, sempre a partir do vizinho mais perto. */
function spreadWater({ width, height, rgb, kind }: World): void {
  const known = Uint8Array.from(kind, (value) => (value === WATER ? 1 : 0));
  let edge = [...known.keys()].filter((i) => known[i]);
  while (edge.length) {
    const next: number[] = [];
    for (const i of edge) {
      const x = i % width;
      for (const [j, inside] of [[i - 1, x > 0], [i + 1, x < width - 1], [i - width, i >= width], [i + width, i < width * (height - 1)]] as const) {
        if (!inside || known[j]) continue;
        known[j] = 1;
        rgb.copyWithin(j * 3, i * 3, i * 3 + 3);
        next.push(j);
      }
    }
    edge = next;
  }
}
