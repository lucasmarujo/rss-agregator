/** Octo e o caranguejo entram andando, param e ficam no lugar, lendo. As folhas dos dois têm os mesmos desenhos, na mesma ordem. */
type Beat = readonly [frames: number, sheet: number];

const BLINK: Beat = [2, 1];
const TURN_PAGE: readonly Beat[] = [[5, 2], [4, 3], [5, 4]];
const BLINK_BEHIND: Beat = [2, 9];

/** Os dois jeitos de ler, sempre sem pressa. Duram o mesmo, para os dois nunca lerem do mesmo jeito. */
export const READINGS = {
  /** O jornal aberto embaixo do rosto, com a página que vira. */
  open: [[56, 0], BLINK, [44, 0], ...TURN_PAGE, [60, 0], BLINK, [52, 0]],
  /** O jornal sobe e fica maior, só com os olhos de fora. Desce um pouco uma vez e volta. */
  behind: [[4, 5], [4, 6], [62, 7], BLINK_BEHIND, [46, 7], [16, 8], [54, 7], BLINK_BEHIND, [32, 7], [4, 6], [4, 5]],
} satisfies Record<string, readonly Beat[]>;
export type Reading = keyof typeof READINGS;

/** Quantos quadros dura cada jeito, a doze por segundo. */
export const READING_FRAMES = 230;
export const ROUND = READING_FRAMES * 2;

/** Os passos, Octo com o jornal aberto e o caranguejo de mãos livres, e o mesmo passo de olhos fechados. */
const STEPS = [10, 11, 10, 12];
const STEP_FRAMES = 3;
const STEP_BLINK = 13;
const BLINK_EVERY = 48;
/** Parado, o caranguejo olha um instante e abre o jornal. Octo já vem com o dele aberto. */
const OPENING: readonly Beat[] = [[5, 10], [4, 14], [4, 15]];
const OPENING_FRAMES = 13;
/** Que parte da caminhada serve para ganhar velocidade, e que parte para perder. */
const EASE = 0.15;
/** Com os pés nesta linha, o personagem e a sombra estão inteiros acima da cena. */
export const ABOVE = -4;

/** A entrada de um personagem: por qual x ele entra no alto da cena, quantos quadros anda e quantos espera antes. */
export interface Entrance { from: number; walk: number; late: number }

/** Quando ele começa a ler. */
export const readyAt = ({ walk, late }: Entrance): number => late + walk + OPENING_FRAMES;

/** Quanto do caminho já andou: sai e chega devagar, e no meio a velocidade é sempre a mesma. */
export function walked(part: number): number {
  if (part > 0.5) return 1 - walked(1 - part);
  return part < EASE ? part ** 2 / (2 * EASE * (1 - EASE)) : (part - EASE / 2) / (1 - EASE);
}

const sheetIn = (beats: readonly Beat[], left: number): number => beats.find(([frames]) => (left -= frames) < 0)![1];

/** O desenho e quanto do caminho já andou, de 0 a 1. Os dois só começam a ler juntos, no quadro `start`. */
export function enterAt(reader: Reader, entrance: Entrance, start: number, frame: number): { sheet: number; part: number } {
  if (frame >= start) return { sheet: poseAt(reader, frame - start).sheet, part: 1 };
  const time = Math.max(0, frame - entrance.late);
  if (time < entrance.walk) {
    const blinking = Math.floor(time) % BLINK_EVERY > BLINK_EVERY - 3;
    const step = STEPS[Math.floor(time / STEP_FRAMES) % STEPS.length];
    return { sheet: blinking ? STEP_BLINK : step, part: walked(time / entrance.walk) };
  }
  const still = Math.floor(time - entrance.walk);
  // Quem chega antes espera o outro com o jornal já aberto.
  return { sheet: still < OPENING_FRAMES ? sheetIn(OPENING, still) : 0, part: 1 };
}

/** Quem começa com o jornal aberto e quem começa atrás dele. */
const ORDER = { octo: ["open", "behind"], crab: ["behind", "open"] } as const satisfies Record<string, readonly Reading[]>;
export type Reader = keyof typeof ORDER;

/** Como o personagem lê neste quadro, e qual desenho mostra. */
export function poseAt(reader: Reader, frame: number): { reading: Reading; sheet: number } {
  const time = Math.floor(frame) % ROUND;
  const reading = ORDER[reader][Math.floor(time / READING_FRAMES)];
  return { reading, sheet: sheetIn(READINGS[reading], time % READING_FRAMES) };
}
