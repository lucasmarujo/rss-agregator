import { ACTS, LOOP, WORK_SHEETS, workAt, type Step } from "./acts.ts";
import type { Cast } from "./cast.ts";
import { drawFading, type Edges } from "./fade.ts";
import { extraFrames, poseOn, type Route } from "./route.ts";
import { sheetOf, SPRITES, type Mode, type Sheets, type SpriteName } from "./sprites.ts";

/** Quadros por segundo dos personagens. */
export const ACTOR_RATE = 12;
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
  /** Onde termina o botão da manchete, ou 0 quando ele fica fora da cena. */
  button: number;
  /** Quantos pixels da tela vale um pixel do desenho. */
  pixel: number;
  /** Quanto o texto e os personagens subiram para caber numa tela baixa. */
  rise: number;
  /** Quanto a margem esquerda do texto passa da que combina com o tamanho dele. */
  indent: number;
}

/** Um personagem neste quadro. x e y são o canto de cima, em pixels do desenho. */
export interface Actor { sprite: SpriteName; sheet: number; x: number; y: number; ground: number }

/** A mudança que vale neste quadro: a última que já começou. */
const stepAt = (steps: readonly Step[], frame: number) => steps.findLast((step) => step[0] <= frame) ?? steps[0];

/**
 * Quem está em cena num quadro, do fundo para a frente. `down` é quanto a areia já desceu com a rolagem.
 * Quem caminha desce junto e sai pela borda. Quem fica no lugar para antes dela, para não aparecer cortado.
 */
export function actorsAt(cast: Cast, stage: Stage, frame: number, down = 0): Actor[] {
  const { pixel } = stage;
  const rise = Math.round(stage.rise / pixel);
  // As posições contam a partir do texto, então para elas a cena termina mais embaixo.
  const height = stage.height / pixel + rise;
  const start = { left: Math.round(stage.indent / pixel), shore: Math.round(stage.shore / pixel) };
  const actors: Actor[] = [];

  const beside = cast.groups.filter((group) => group.besideButton).map((group) => group.at[0]);
  const push = Math.max(0, Math.ceil((stage.button + 12) / pixel) - start.left - Math.min(...beside));
  for (const { act, at, from, besideButton } of cast.groups) {
    const x = start[from] + at[0] + (besideButton ? push : 0);
    const lowest = Math.max(...ACTS[act].map(({ ground }) => at[1] + ground));
    const y = at[1] + Math.min(down, Math.max(0, Math.floor(height) - 3 - lowest)) - rise;
    for (const { sprite, ground, steps } of ACTS[act]) {
      const [, sheet, stepX, stepY, floor = ground] = stepAt(steps, frame % LOOP);
      const drawing = sprite === "sand" ? sheet + workAt(frame) * WORK_SHEETS : sheet;
      actors.push({ sprite, sheet: drawing, x: x + stepX, y: y + stepY, ground: y + floor });
    }
  }

  const loop = LOOP + Math.max(...cast.routes.map((route) => extraFrames(route, height)));
  for (const route of cast.routes) {
    const pose = walkerAt(route, frame, loop, height);
    if (!pose) continue;
    const ground = pose.y + down - rise;
    const { width, height: tall } = SPRITES[route.sprite];
    actors.push({ sprite: route.sprite, sheet: pose.sheet, x: start[route.along] + pose.x - width / 2, y: ground - tall + 1, ground });
  }
  return actors.sort((a, b) => a.ground - b.ground);
}

const walkerAt = (route: Route, frame: number, loop: number, height: number) =>
  poseOn(route, (((frame - route.enter) % loop) + loop) % loop, height);

const walks = (sprite: SpriteName) => sprite === "octo" || sprite === "crab";

/** Desenha quem está na areia. Cada pixel do canvas é um pixel do desenho, e o CSS amplia sem borrar. */
export function drawActors(context: CanvasRenderingContext2D, sheets: Sheets, actors: readonly Actor[], mode: Mode, edges: Edges): void {
  for (const actor of actors) if (!walks(actor.sprite)) drawShadow(context, actor, mode, actor.x, actor.y);
  for (const actor of actors) {
    const { sprite, sheet, x, y } = actor;
    const { width, height } = SPRITES[sprite];
    const image = sheets.get(sheetOf(sprite, mode))!;
    if (!walks(sprite)) {
      context.drawImage(image, sheet * width, 0, width, height, x, y, width, height);
      continue;
    }
    // Quem atravessa a cena some com a própria sombra, que passa um pouco dos pés.
    drawFading(context, edges, x, y, width, height + 4, (at) => {
      drawShadow(at, actor, mode, 0, 0);
      at.drawImage(image, sheet * width, 0, width, height, 0, 0, width, height);
    });
  }
}

/** A sombra do personagem, com o canto de cima dele desenhado em left, top. */
function drawShadow(context: CanvasRenderingContext2D, { sprite, y, ground }: Actor, mode: Mode, left: number, top: number): void {
  const { width, shadow } = SPRITES[sprite];
  // Quanto mais alta a bola, menor a sombra dela.
  const size = sprite === "ball" ? shadow * (1 - Math.min(0.7, Math.max(0, ground - y - 8) / 100)) : shadow;
  if (!size) return;
  context.fillStyle = SHADOWS[mode];
  SHADOW_ROWS.forEach((part, row) => {
    const half = Math.max(1, Math.round((size * part) / 2));
    context.fillRect(Math.round(left + width / 2) - half, top + ground - y - 2 + row, half * 2, 1);
  });
}
