import type { Art } from "./art.ts";
import { flow } from "./sea.ts";
import { frontAt } from "./world.ts";

export const HERMES = { width: 60, height: 62, /** O meio da prancha, que é o ponto preso à água. */ board: [30, 52] } as const;
/** A distância até a beira: na água escura, atrás da onda. */
export const DEPTH = 46;
/** Quadradinhos que desce por segundo, e quantos começa acima da tela. */
const SPEED = 7;
const ABOVE = 14;
const SLOPE = 0.64;

interface Water { cell: number; columns: number; offsetX: number; offsetY: number }

/** A arte só tem linhas inteiras: entre duas, a beira é a média delas. */
function shoreAt(art: Pick<Art, "front">, y: number): number {
  const row = Math.floor(y);
  const part = y - row;
  return frontAt(art as Art, row) * (1 - part) + frontAt(art as Art, row + 1) * part;
}

/** A distância que cabe na tela: nas estreitas, a água escura fica mais perto da beira. */
export const depthFor = (columns: number) => (columns < 160 ? 30 : DEPTH);

/** Onde está a prancha, em quadradinhos. Ela desce ao longo da onda e se mexe junto com a água debaixo dela. */
export function rideAt(time: number, art: Pick<Art, "front">, water: Water, rows: number): { x: number; y: number } {
  const depth = depthFor(water.columns);
  const row = ((time * SPEED + ABOVE) % (rows + ABOVE * 2)) - ABOVE;
  const y = row - water.offsetY;
  const x = shoreAt(art, y) + depth / SLOPE;
  const { dx, dy } = flow(time, depth, x * 0.77 + y * SLOPE);
  // O mar busca a cor na posição somada, então o desenho da água anda para o lado oposto.
  return { x: Math.round(x + water.offsetX - dx), y: Math.round(row - dy) };
}

/** Balança com a onda, e de vez em quando fecha os olhos. */
export function surfingSheet(time: number): number {
  const sheet = [2, 3, 0, 1][Math.floor(time * 5) % 4];
  return time % 4.8 > 4.2 && sheet === 0 ? 4 : sheet;
}

export async function loadHermes(): Promise<HTMLImageElement> {
  const image = new Image();
  image.src = "/static/img/beach/hermes.png";
  await image.decode();
  return image;
}
