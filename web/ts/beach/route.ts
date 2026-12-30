/** Onde os pés tocam o chão, em pixels do desenho. */
export type Point = readonly [x: number, y: number];

/** O passeio de quem anda na areia: entra pelo alto da cena, desce até `to`, para um pouco, dá meia-volta e sai por onde entrou. */
export interface Route {
  sprite: "octo" | "crab";
  /** Por onde entra e sai: o x na linha de cima da cena. */
  from: number;
  to: Point;
  /** Quantos quadros sai depois do outro. */
  late: number;
}

/** O tempo de um passeio, em quadros: quanto leva para descer e quanto fica fora da cena entre um passeio e outro. */
export interface Pace { walk: number; away: number }

/** Os passos, o mesmo passo de olhos fechados, e os desenhos da virada e das costas. */
const WALKS = {
  octo: {
    steps: [0, 0, 0, 1, 1, 2, 2, 2, 3, 3], blink: { 0: 11, 2: 13, 3: 12 } as Record<number, number>,
    turn: [18, 19, 20, 21], back: [21, 22, 21, 23],
  },
  crab: {
    steps: [0, 1, 1, 2, 3, 3], blink: { 0: 11, 1: 6, 2: 7, 3: 10 } as Record<number, number>,
    turn: [12, 13, 14, 15], back: [15, 16, 15, 17],
  },
};
/** As pernas trocam mais devagar que os outros gestos, para combinar com o passo lento. */
const STEP_RATE = 0.7;
const BLINK_EVERY = 47;
/** Quantos quadros fica parado embaixo, e quantos leva para dar meia-volta. */
export const REST = 48;
export const TURN = 12;
/** Que parte da caminhada serve para ganhar velocidade, e que parte para perder. */
const EASE = 0.2;
/** Com os pés nesta linha, o personagem e a sombra estão inteiros acima da cena. */
export const ABOVE = -4;

function restingSheet(sprite: Route["sprite"], time: number): number {
  const frame = Math.floor(time);
  // O caranguejo abre o jornal e pisca uma vez.
  if (sprite === "crab") return frame < 5 || frame >= 43 ? 0 : frame >= 22 && frame < 25 ? 9 : 8;
  // Octo já vem lendo e, parado, vira a página.
  if (frame >= 14 && frame < 20) return frame - 9;
  return frame >= 33 && frame < 35 ? 17 : 4;
}

/** Quanto do caminho já andou: sai e chega devagar, e no meio a velocidade é sempre a mesma. */
export function walked(part: number): number {
  if (part > 0.5) return 1 - walked(1 - part);
  return part < EASE ? part ** 2 / (2 * EASE * (1 - EASE)) : (part - EASE / 2) / (1 - EASE);
}

/** `part` é quanto do caminho já desceu: 0 fora da cena, 1 embaixo. */
export interface Pose { sheet: number; x: number; y: number; part: number }

/** Quantos quadros alguém fica à vista: a descida, a parada, a meia-volta e a subida. */
export const onStage = (walk: number) => walk * 2 + REST + TURN;
export const roundTrip = ({ walk, away }: Pace) => onStage(walk) + away;

/** Onde está o personagem. `frame` pode cair entre dois quadros. */
export function poseOn(route: Route, pace: Pace, frame: number): Pose {
  const { sprite, from, to, late } = route;
  const { walk } = pace;
  const trip = roundTrip(pace);
  const time = (((frame - late) % trip) + trip) % trip;
  const at = (sheet: number, part: number): Pose => ({ sheet, x: from + (to[0] - from) * part, y: ABOVE + (to[1] - ABOVE) * part, part });
  const { steps, blink, turn, back } = WALKS[sprite];
  const stepAt = (since: number) => steps[Math.floor(since * STEP_RATE) % steps.length];
  if (time < walk) {
    const step = stepAt(time);
    const blinking = Math.floor(time) % BLINK_EVERY > BLINK_EVERY - 3;
    return at((blinking && blink[step]) || step, walked(time / walk));
  }
  const still = time - walk;
  if (still < REST) return at(restingSheet(sprite, still), 1);
  if (still < REST + TURN) return at(turn[Math.floor(((still - REST) * turn.length) / TURN)], 1);
  const climb = still - REST - TURN;
  return climb < walk ? at(back[stepAt(climb)], 1 - walked(climb / walk)) : at(0, 0);
}
