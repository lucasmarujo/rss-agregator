/** A arte da V7 lida quadradinho por quadradinho: ela dá a cor e a forma, e o código dá o movimento. */
export const ART_WIDTH = 192;
export const ART_HEIGHT = 108;

/** De que é feito cada quadradinho. A ordem importa: de FILM para cima, a água está cobrindo a areia. */
export const SAND = 0;
export const FILM = 1;
export const FOAM = 2;
export const SHADE = 3;
export const WATER = 4;

export interface Art {
  /** Cor de cada quadradinho, três números por posição. */
  color: Uint8ClampedArray;
  kind: Uint8Array;
  /** Coluna onde a espuma começa, em cada linha. */
  front: Float32Array;
}

export function kindOf(r: number, g: number, b: number): number {
  const darkest = Math.min(r, g, b);
  if (darkest > 176 && b >= r - 6) return FOAM;
  if (b - r < 45) return SAND;
  // O azul da sombra da espuma puxa para o roxo; o da água puxa para o verde.
  return b - g > 45 && r > 60 ? SHADE : WATER;
}

export function classify(color: Uint8ClampedArray): Art {
  const kind = new Uint8Array(ART_WIDTH * ART_HEIGHT);
  for (let i = 0; i < kind.length; i++) kind[i] = kindOf(color[i * 3], color[i * 3 + 1], color[i * 3 + 2]);

  const first = new Float32Array(ART_HEIGHT);
  for (let y = 0; y < ART_HEIGHT; y++) {
    let x = 0;
    // Um pingo solto não é a beira: precisa de três quadradinhos de água em quatro.
    while (x < ART_WIDTH - 4 && wetCount(kind, x, y) < 3) x++;
    first[y] = x;
    for (; x < ART_WIDTH; x++) if (kind[y * ART_WIDTH + x] === SAND) kind[y * ART_WIDTH + x] = FILM;
  }

  const front = first.map((_, y) => {
    let sum = 0;
    for (let k = -9; k <= 9; k++) sum += first[Math.min(ART_HEIGHT - 1, Math.max(0, y + k))];
    return sum / 19;
  });
  return { color, kind, front };
}

function wetCount(kind: Uint8Array, x: number, y: number): number {
  let count = 0;
  for (let k = 0; k < 4; k++) if (kind[y * ART_WIDTH + x + k] !== SAND) count++;
  return count;
}

export async function loadArt(url: string): Promise<Art> {
  const image = new Image();
  image.src = url;
  await image.decode();
  const cell = image.naturalWidth / ART_WIDTH;
  const canvas = document.createElement("canvas");
  canvas.width = image.naturalWidth;
  canvas.height = image.naturalHeight;
  const context = canvas.getContext("2d", { willReadFrequently: true });
  if (!context) throw new Error("canvas 2d indisponível");
  context.drawImage(image, 0, 0);
  const { data } = context.getImageData(0, 0, canvas.width, canvas.height);

  // Média só do miolo de cada quadradinho: a borda vem borrada do JPEG.
  const color = new Uint8ClampedArray(ART_WIDTH * ART_HEIGHT * 3);
  const from = Math.floor(cell * 0.25);
  const to = Math.ceil(cell * 0.75);
  for (let y = 0; y < ART_HEIGHT; y++) {
    for (let x = 0; x < ART_WIDTH; x++) {
      const sum = [0, 0, 0];
      for (let j = from; j < to; j++) {
        for (let i = from; i < to; i++) {
          const p = ((y * cell + j) * canvas.width + x * cell + i) * 4;
          for (let c = 0; c < 3; c++) sum[c] += data[p + c];
        }
      }
      for (let c = 0; c < 3; c++) color[(y * ART_WIDTH + x) * 3 + c] = sum[c] / (to - from) ** 2;
    }
  }
  return classify(color);
}
