import { hash } from "./noise.ts";

/** As bordas da cena que ficam no meio da página, em linhas do canvas. Onde não há corte aparente, a borda é null. */
export interface Edges { top: number | null; bottom: number | null }

/** Em quantas linhas o personagem se desfaz, antes de chegar na borda. */
const BAND = 34;

/** Quanto sobra do desenho numa linha: 1 inteiro, 0 nada. */
export function keptAt(row: number, { top, bottom }: Edges): number {
  const above = bottom === null ? 1 : (bottom - row) / BAND;
  const below = top === null ? 1 : (row + 1 - top) / BAND;
  return Math.max(0, Math.min(1, above, below));
}

let scratch: CanvasRenderingContext2D | null = null;

/** Desenha e, perto das bordas, apaga quadradinho por quadradinho, como a onda faz no fim da cena. */
export function drawFading(target: CanvasRenderingContext2D, edges: Edges, x: number, y: number, width: number, height: number, paint: (context: CanvasRenderingContext2D) => void): void {
  if (keptAt(y, edges) === 1 && keptAt(y + height - 1, edges) === 1) {
    target.save();
    target.translate(x, y);
    paint(target);
    target.restore();
    return;
  }
  scratch ??= document.createElement("canvas").getContext("2d", { willReadFrequently: true })!;
  // Mudar o tamanho também limpa o canvas.
  scratch.canvas.width = width;
  scratch.canvas.height = height;
  paint(scratch);
  const pixels = scratch.getImageData(0, 0, width, height);
  for (let row = 0; row < height; row++) {
    const kept = keptAt(y + row, edges);
    // O sorteio é por ponto do desenho, então quem some não volta a piscar.
    for (let column = 0; column < width; column++) if (hash(column, row, 5) >= kept) pixels.data[(row * width + column) * 4 + 3] = 0;
  }
  scratch.putImageData(pixels, 0, 0);
  target.drawImage(scratch.canvas, x, y);
}
