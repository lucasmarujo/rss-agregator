import { ART_HEIGHT, ART_WIDTH, SAND, type Art } from "./art.ts";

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
  rgb: Uint8ClampedArray;
  kind: Uint8Array;
  /** Areia seca que existe debaixo da água. */
  sand: Uint8ClampedArray;
  /** Distância até a beira: negativa na areia, positiva no mar. */
  depth: Float32Array;
  /** Posição ao longo da beira. */
  along: Float32Array;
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
    rgb: new Uint8ClampedArray(w * h * 3), sand: new Uint8ClampedArray(w * h * 3),
    kind: new Uint8Array(w * h), depth: new Float32Array(w * h), along: new Float32Array(w * h),
  };
  for (let row = 0; row < h; row++) {
    const y = row - MARGIN - offsetY;
    const front = frontAt(art, y);
    for (let column = 0; column < w; column++) {
      const x = column - MARGIN - offsetX;
      const i = row * w + column;
      const [ax, ay] = place(x, y);
      const a = ay * ART_WIDTH + ax;
      const kind = art.kind[a];
      // Onde a arte só tem água, a areia vem do canto esquerdo dela.
      const under = kind === SAND ? a : ay * ART_WIDTH + (((x % 58) + 58) % 58);
      world.kind[i] = kind;
      world.depth[i] = (x - front) * 0.64;
      world.along[i] = x * 0.77 + y * 0.64;
      for (let c = 0; c < 3; c++) {
        world.rgb[i * 3 + c] = art.color[a * 3 + c];
        world.sand[i * 3 + c] = art.color[under * 3 + c] + lift[c];
      }
    }
  }
  return world;
}
