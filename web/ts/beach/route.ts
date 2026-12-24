import { SPRITES } from "./sprites.ts";

/** Onde os pés tocam o chão, em pixels do desenho. */
export type Point = readonly [x: number, y: number];
export type Rest = "read" | "look" | "news";
/** Andar até um ponto ou parar um pouco, em quadros. */
export type Leg = { to: Point; frames: number } | { rest: Rest; frames: number };

/** O caminho de quem atravessa a areia. O último trecho segue reto até a saída da cena, seja qual for a altura dela. */
export interface Route {
  sprite: "octo" | "crab";
  /** Quadro em que entra. Negativo: a cena começa com o personagem já no caminho. */
  enter: number;
  from: Point;
  legs: readonly Leg[];
}

/** Os passos, e o mesmo passo de olhos fechados. */
const WALKS = {
  octo: { steps: [0, 0, 0, 1, 1, 2, 2, 2, 3, 3], blink: { 0: 11, 2: 13, 3: 12 } as Record<number, number> },
  crab: { steps: [0, 1, 1, 2, 3, 3], blink: { 0: 11, 1: 6, 2: 7, 3: 10 } as Record<number, number> },
};
const BLINK_EVERY = 47;

function restingSheet(rest: Rest, frame: number): number {
  if (rest === "look") return 4 + (Math.floor(frame / 3) % 2);
  if (rest === "news") return frame >= 6 && frame < 9 ? 9 : 8;
  // Octo lê parado e, no meio da leitura, vira a página.
  if (frame >= 20 && frame < 26) return frame - 15;
  return frame >= 35 && frame < 37 ? 17 : 4;
}

/** Quantos quadros o último trecho leva até o personagem sumir inteiro da cena. */
export function exitFrames(route: Route, height: number): number {
  const { legs, sprite } = route;
  const last = legs[legs.length - 1];
  if (!("to" in last)) return last.frames;
  const start = legs.slice(0, -1).findLast((leg) => "to" in leg)?.to ?? route.from;
  const speedX = (last.to[0] - start[0]) / last.frames;
  const speedY = (last.to[1] - start[1]) / last.frames;
  const down = speedY > 0 ? (height + SPRITES[sprite].height + 2 - start[1]) / speedY : Infinity;
  const left = speedX < 0 ? (start[0] + SPRITES[sprite].width / 2 + 2) / -speedX : Infinity;
  return Math.ceil(Math.min(down, left));
}

export interface Pose { sheet: number; x: number; y: number }

/** Onde está o personagem depois de tantos quadros de caminho, ou null quando já saiu. */
export function poseOn(route: Route, frame: number, height: number): Pose | null {
  let left = frame;
  let [x, y] = route.from;
  const last = route.legs.length - 1;
  for (const [index, leg] of route.legs.entries()) {
    const frames = index === last ? exitFrames(route, height) : leg.frames;
    if ("rest" in leg) {
      if (left < frames) return { sheet: restingSheet(leg.rest, left), x: Math.round(x), y: Math.round(y) };
    } else {
      if (left < frames) {
        const walk = WALKS[route.sprite];
        const step = walk.steps[left % walk.steps.length];
        return {
          sheet: (frame % BLINK_EVERY > BLINK_EVERY - 3 && walk.blink[step]) || step,
          x: Math.round(x + ((leg.to[0] - x) * left) / leg.frames),
          y: Math.round(y + ((leg.to[1] - y) * left) / leg.frames),
        };
      }
      [x, y] = leg.to;
    }
    left -= frames;
  }
  return null;
}

/** Quadros a mais que a volta precisa quando a cena é mais alta que o caminho desenhado. */
export const extraFrames = (route: Route, height: number) =>
  Math.max(0, exitFrames(route, height) - route.legs[route.legs.length - 1].frames);
