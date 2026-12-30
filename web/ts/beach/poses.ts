/** Octo e o caranguejo ficam no lugar, lendo. As folhas dos dois têm os mesmos desenhos, na mesma ordem. */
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
/** O quadro da cena parada: Octo com o jornal aberto e o caranguejo atrás do dele. */
export const STILL_FRAME = 24;

/** Quem começa com o jornal aberto e quem começa atrás dele. */
const ORDER = { octo: ["open", "behind"], crab: ["behind", "open"] } as const satisfies Record<string, readonly Reading[]>;
export type Reader = keyof typeof ORDER;

/** Como o personagem lê neste quadro, e qual desenho mostra. */
export function poseAt(reader: Reader, frame: number): { reading: Reading; sheet: number } {
  const time = Math.floor(frame) % ROUND;
  const reading = ORDER[reader][Math.floor(time / READING_FRAMES)];
  let left = time % READING_FRAMES;
  const beats: readonly Beat[] = READINGS[reading];
  return { reading, sheet: beats.find(([frames]) => (left -= frames) < 0)![1] };
}
