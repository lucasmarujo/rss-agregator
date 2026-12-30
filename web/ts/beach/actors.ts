import { ACTS, LOOP, WORK_SHEETS, workAt, type Step } from "./acts.ts";
import type { Cast } from "./cast.ts";
import { drawFading, keptAt, type Edges } from "./fade.ts";
import { ABOVE, enterAt, readyAt } from "./poses.ts";
import { sheetOf, SPRITES, type Mode, type Sheets, type SpriteName } from "./sprites.ts";

/** Quadros por segundo dos personagens. */
export const ACTOR_RATE = 12;
/** Neste quadro da volta os grupos aparecem inteiros. */
const STILL_STEP = 24;
const SHADOWS: Record<Mode, string> = { light: "rgb(120 84 40 / .37)", dark: "rgb(0 0 0 / .59)" };
/** A sombra é feita de cinco faixas, mais largas no meio. */
const SHADOW_ROWS = [0.7, 0.94, 1, 0.94, 0.7];

/** O espaço da cena, em pixels da tela. */
export interface Stage {
  width: number;
  /** Até onde a cena aparece. No Jornal, a folha cobre o resto. */
  height: number;
  /** Onde a arte da onda começa. */
  shore: number;
  /** Quantos pixels da tela vale um pixel do desenho. */
  pixel: number;
  /** Quanto o texto e os personagens subiram para caber numa tela baixa. */
  rise: number;
  /** Quanto a margem esquerda do texto passa da que combina com o tamanho dele. */
  indent: number;
}

/** Um personagem neste quadro. x e y são o canto de cima, em pixels do desenho. Quem anda pode estar entre dois pixels. */
export interface Actor { sprite: SpriteName; sheet: number; x: number; y: number; ground: number }

/** A mudança que vale neste quadro: a última que já começou. */
const stepAt = (steps: readonly Step[], frame: number) => steps.findLast((step) => step[0] <= frame) ?? steps[0];

/**
 * Quem está em cena num quadro, do fundo para a frente. `down` é quanto a areia já desceu com a rolagem.
 * Todos param antes da borda, para ninguém aparecer cortado. Octo e o caranguejo entram pelo alto.
 */
export function actorsAt(cast: Cast, stage: Stage, frame: number, down = 0): Actor[] {
  const { pixel } = stage;
  const rise = Math.round(stage.rise / pixel);
  // As posições contam a partir do texto, então para elas a cena termina mais embaixo.
  const height = stage.height / pixel + rise;
  const start = { left: Math.round(stage.indent / pixel), shore: Math.round(stage.shore / pixel) };
  const actors: Actor[] = [];
  /** Quanto dá para descer sem passar da borda. */
  const room = (lowest: number) => Math.min(down, Math.max(0, Math.floor(height) - 3 - lowest));

  for (const { act, at, from } of cast.groups) {
    const x = start[from] + at[0];
    const lowest = Math.max(...ACTS[act].map(({ ground }) => at[1] + ground));
    const y = at[1] + room(lowest) - rise;
    for (const { sprite, ground, steps } of ACTS[act]) {
      const [, sheet, stepX, stepY, floor = ground] = stepAt(steps, frame % LOOP);
      const drawing = sprite === "sand" ? sheet + workAt(Math.floor(frame)) * WORK_SHEETS : sheet;
      actors.push({ sprite, sheet: drawing, x: x + stepX, y: y + stepY, ground: y + floor });
    }
  }

  // Os dois descem juntos com a rolagem, para um não alcançar o outro.
  const readersRoom = room(Math.max(...cast.readers.map(({ at }) => at[1])));
  const ready = Math.max(...cast.readers.map(({ entrance }) => readyAt(entrance)));
  for (const { sprite, at, from, entrance } of cast.readers) {
    const { sheet, part } = enterAt(sprite, entrance, ready, frame);
    // A rolagem conta aos poucos, para o alto do caminho ficar sempre fora da cena.
    const ground = ABOVE + (at[1] - ABOVE + readersRoom) * part - rise;
    const { width, height: tall } = SPRITES[sprite];
    // Nas telas mais estreitas, a areia encosta na borda.
    const x = Math.max(0, start[from] + entrance.from + (at[0] - entrance.from) * part - width / 2);
    actors.push({ sprite, sheet, x, y: ground - tall + 1, ground });
  }
  return actors.sort((a, b) => a.ground - b.ground);
}

/** O quadro da cena parada: os grupos no começo da volta deles, e os dois já lendo, um de cada jeito. */
export const stillFrame = (cast: Cast): number =>
  LOOP * Math.ceil(Math.max(...cast.readers.map(({ entrance }) => readyAt(entrance))) / LOOP) + STILL_STEP;

/** Desenha quem está na areia. `scale` é quantos pixels do canvas vale um pixel do desenho. */
export function drawActors(context: CanvasRenderingContext2D, sheets: Sheets, actors: readonly Actor[], mode: Mode, scale: number, edges: Edges): void {
  for (const actor of actors) {
    context.globalAlpha = keptAt(actor.ground, edges);
    drawShadow(context, actor, mode, scale);
  }
  context.globalAlpha = 1;
  for (const { sprite, sheet, x, y } of actors) {
    const { width, height } = SPRITES[sprite];
    const image = sheets.get(sheetOf(sprite, mode))!;
    if (keptAt(y, edges) < 1) {
      context.setTransform(scale, 0, 0, scale, 0, 0);
      drawFading(context, edges, x, y, width, height, (at) => at.drawImage(image, sheet * width, 0, width, height, 0, 0, width, height));
      context.resetTransform();
      continue;
    }
    context.drawImage(image, sheet * width, 0, width, height, Math.round(x * scale), Math.round(y * scale), Math.round(width * scale), Math.round(height * scale));
  }
}

function drawShadow(context: CanvasRenderingContext2D, { sprite, x, y, ground }: Actor, mode: Mode, scale: number): void {
  const { width, shadow } = SPRITES[sprite];
  // Quanto mais alta a bola, menor a sombra dela.
  const size = sprite === "ball" ? shadow * (1 - Math.min(0.7, Math.max(0, ground - y - 8) / 100)) : shadow;
  if (!size) return;
  context.fillStyle = SHADOWS[mode];
  const middle = Math.round((x + width / 2) * scale);
  const top = Math.round((ground - 2) * scale);
  SHADOW_ROWS.forEach((part, row) => {
    const half = Math.round(Math.max(1, Math.round((size * part) / 2)) * scale);
    // Cada faixa começa onde a de cima acaba, sem fresta.
    const from = Math.round(row * scale);
    context.fillRect(middle - half, top + from, half * 2, Math.round((row + 1) * scale) - from);
  });
}
