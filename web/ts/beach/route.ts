/** Onde os pés tocam o chão, em pixels do desenho. */
export type Point = readonly [x: number, y: number];
type Rest = "read" | "look" | "news";

/** O vai e vem de quem anda na areia: desce até `to`, para um pouco e volta para `from`. */
export interface Route {
  sprite: "octo" | "crab";
  from: Point;
  to: Point;
  /** O que faz parado em cima e parado embaixo. */
  rests: readonly [top: Rest, bottom: Rest];
  /** Quantos quadros sai depois do outro. */
  late: number;
}

/** Os passos, e o mesmo passo de olhos fechados. */
const WALKS = {
  octo: { steps: [0, 0, 0, 1, 1, 2, 2, 2, 3, 3], blink: { 0: 11, 2: 13, 3: 12 } as Record<number, number> },
  crab: { steps: [0, 1, 1, 2, 3, 3], blink: { 0: 11, 1: 6, 2: 7, 3: 10 } as Record<number, number> },
};
/** As pernas trocam mais devagar que os outros gestos, para combinar com o passo lento. */
const STEP_RATE = 0.7;
const BLINK_EVERY = 47;
/** Quantos quadros fica parado em cada ponta, e em que quadro da primeira parada a cena começa. */
export const REST = 84;
const START = 54;
/** Que parte da caminhada serve para ganhar velocidade, e que parte para perder. */
const EASE = 0.2;

function restingSheet(rest: Rest, time: number): number {
  const frame = Math.floor(time) % 48;
  if (rest === "look") return 4 + (Math.floor(frame / 3) % 2);
  if (rest === "news") return frame >= 6 && frame < 9 ? 9 : 8;
  // Octo lê parado e, no meio da leitura, vira a página.
  if (frame >= 20 && frame < 26) return frame - 15;
  return frame >= 35 && frame < 37 ? 17 : 4;
}

/** Quanto do caminho já andou: sai e chega devagar, e no meio a velocidade é sempre a mesma. */
export function walked(part: number): number {
  if (part > 0.5) return 1 - walked(1 - part);
  return part < EASE ? part ** 2 / (2 * EASE * (1 - EASE)) : (part - EASE / 2) / (1 - EASE);
}

export interface Pose { sheet: number; x: number; y: number }

/** Quantos quadros dura uma ida e volta, com as duas paradas. */
export const roundTrip = (walk: number) => (walk + REST) * 2;

/** Onde está o personagem. `walk` é quantos quadros ele leva para descer, e `frame` pode cair entre dois quadros. */
export function poseOn(route: Route, walk: number, frame: number): Pose {
  const { sprite, from, to, rests, late } = route;
  const trip = roundTrip(walk);
  const time = (((frame + START - late) % trip) + trip) % trip;
  const half = time % (REST + walk);
  const back = time >= REST + walk;
  const at = (part: number) => ({ x: from[0] + (to[0] - from[0]) * part, y: from[1] + (to[1] - from[1]) * part });
  if (half < REST) return { sheet: restingSheet(rests[back ? 1 : 0], half), ...at(back ? 1 : 0) };
  const part = walked((half - REST) / walk);
  const { steps, blink } = WALKS[sprite];
  const step = steps[Math.floor((half - REST) * STEP_RATE) % steps.length];
  const blinking = Math.floor(time) % BLINK_EVERY > BLINK_EVERY - 3;
  return { sheet: (blinking && blink[step]) || step, ...at(back ? 1 - part : part) };
}
