export const SPRITE_WIDTH = 42;
export const SPRITE_HEIGHT = 34;
/** Uma linha a mais em cima, para a página do livro subir, e embaixo, para a sombra. */
const TOP = 1;
const HEIGHT = SPRITE_HEIGHT + TOP + 1;

type Grid = (string | null)[][];

const SKIN = "#FF7DB4";
const FRAME = "#1B2440";
const PUPIL = "#17171B";
const PAPER = "#FFFFFF";
const FOLD = "#C9D6F2";

/** O SVG do polvo é feito de retângulos: cada um vira quadradinhos de cor. */
export function parseSprite(svg: string): Grid {
  const grid: Grid = Array.from({ length: SPRITE_HEIGHT }, () => new Array<string | null>(SPRITE_WIDTH).fill(null));
  for (const [, fill, path] of svg.matchAll(/fill="([^"]+)" d="([^"]+)"/g)) {
    for (const [, x, y, w, h] of path.matchAll(/M(\d+) (\d+)h(\d+)v(\d+)/g)) {
      for (let j = 0; j < +h; j++) for (let i = 0; i < +w; i++) grid[+y + j][+x + i] = fill;
    }
  }
  return grid;
}

/** O que o polvo está fazendo neste instante. */
export interface Pose {
  breath: 0 | 1;
  blink: boolean;
  look: -1 | 0 | 1;
  leftArm: 0 | 1;
  rightArm: 0 | 1;
  /** Página no ar: de 1, saindo da direita, a -1, chegando na esquerda. */
  page: number | null;
}

export function poseAt(time: number): Pose {
  const blinkAt = time % 4.3;
  const turning = time % 9.5 - 6;
  const reading = (time % 9.5) / 9.5;
  return {
    breath: time % 3.4 < 1.5 ? 1 : 0,
    blink: blinkAt > 3.9 && blinkAt < 4.1,
    look: reading < 0.3 ? -1 : reading < 0.6 ? 1 : 0,
    leftArm: time % 2.8 < 1.2 ? 1 : 0,
    rightArm: (time + 1.5) % 3.3 < 1.4 ? 1 : 0,
    page: turning > 0 && turning < 0.8 ? 1 - turning / 0.4 : null,
  };
}

export function drawOctopus(context: CanvasRenderingContext2D, grid: Grid, pose: Pose, shadow: string): void {
  const dot = (x: number, y: number, color: string, w = 1, h = 1) => {
    context.fillStyle = color;
    context.fillRect(x, y + TOP, w, h);
  };
  context.clearRect(0, 0, SPRITE_WIDTH, HEIGHT);
  dot(9 + pose.breath, 32, shadow, 24 - pose.breath * 2, 3);

  const part = (fromY: number, toY: number, fromX: number, toX: number, lift: number) => {
    for (let y = fromY; y < toY; y++) {
      for (let x = fromX; x < toX; x++) {
        const color = grid[y][x];
        if (color) dot(x, y + lift, color);
      }
    }
  };
  // Pés, livro e barriga ficam no chão. Os braços e a cabeça se mexem em volta.
  part(27, SPRITE_HEIGHT, 0, SPRITE_WIDTH, 0);
  part(14, 27, 8, 34, 0);
  part(16, 27, 0, 8, -pose.leftArm);
  part(16, 27, 34, SPRITE_WIDTH, -pose.rightArm);
  if (pose.leftArm) dot(4, 26, SKIN, 4);
  if (pose.rightArm) dot(34, 26, SKIN, 4);
  part(0, 14, 8, 34, pose.breath);

  const eyes = 10 + pose.breath;
  for (const x of [15, 23]) {
    if (pose.blink) {
      dot(x, eyes, SKIN, 4, 4);
      dot(x, eyes + 2, FRAME, 4);
    } else {
      dot(x, eyes, PAPER, 4, 4);
      dot(x + 1 + pose.look, eyes + 2, PUPIL, 2, 2);
    }
  }
  if (pose.page !== null) drawPage(dot, pose.page);
}

function drawPage(dot: (x: number, y: number, color: string, w?: number, h?: number) => void, turn: number): void {
  const reach = Math.round(Math.abs(turn) * 10);
  const side = turn >= 0 ? 1 : -1;
  for (let k = 0; k <= reach; k++) {
    // A folha faz uma barriga no meio do caminho.
    const rise = Math.round((1 - Math.abs(turn)) * 3 * (k / Math.max(1, reach)));
    const x = side > 0 ? 21 + k : 20 - k;
    dot(x, 17 - rise, k === reach ? FOLD : PAPER, 1, 11);
  }
}

export async function loadOctopus(url: string): Promise<Grid> {
  const response = await fetch(url);
  if (!response.ok) throw new Error(`polvo: ${response.status}`);
  return parseSprite(await response.text());
}

export function octopusCanvas(): HTMLCanvasElement {
  const canvas = document.createElement("canvas");
  canvas.width = SPRITE_WIDTH;
  canvas.height = HEIGHT;
  canvas.className = "beach-octopus";
  return canvas;
}
