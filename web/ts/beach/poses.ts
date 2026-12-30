/** Octo e o caranguejo ficam no lugar e trocam de passatempo. As folhas dos dois têm os mesmos desenhos, na mesma ordem. */
type Beat = readonly [frames: number, sheet: number];

const times = (count: number, beats: readonly Beat[]): Beat[] => Array.from({ length: count }, () => beats).flat();

/** Parado, com as mãos vazias, antes de cada passatempo. */
const IDLE: readonly Beat[] = [[18, 0], [2, 1], [10, 0]];
const TURN_PAGE: readonly Beat[] = [[3, 5], [3, 6], [3, 7]];
const SHAKE_PAPER: readonly Beat[] = [[4, 12], [4, 11], [4, 12]];

/** Cada passatempo pega o objeto, usa com calma e guarda. Todos duram o mesmo, para os dois nunca fazerem a mesma coisa. */
export const HOBBIES = {
  book: [
    ...IDLE, [4, 2], [4, 3], [36, 4], [2, 8], [28, 4], ...TURN_PAGE, [38, 4], [2, 8], [30, 4], ...TURN_PAGE, [34, 4], [4, 3], [4, 2],
  ],
  juice: [
    ...IDLE, [4, 14], [4, 15], [26, 16], [2, 25], [14, 16], [4, 17], [12, 18], [10, 19], [4, 20], [44, 21],
    [4, 20], [12, 19], [12, 22], [4, 23], [40, 24], [4, 26], [4, 27],
  ],
  news: [
    ...IDLE, [4, 9], [4, 10], ...times(2, [[36, 11], [2, 13], [20, 11], ...SHAKE_PAPER]), [40, 11], [2, 13], [6, 11], [4, 10], [4, 9],
  ],
} satisfies Record<string, readonly Beat[]>;
export type Hobby = keyof typeof HOBBIES;

/** Quantos quadros dura cada passatempo, a doze por segundo. */
export const HOBBY_FRAMES = 234;
export const ROUND = HOBBY_FRAMES * 3;

/** Um começa no meio do passatempo do outro, para os dois não trocarem juntos. */
const TURNS = {
  octo: { order: ["book", "juice", "news"], ahead: 60 },
  crab: { order: ["juice", "news", "book"], ahead: 60 + HOBBY_FRAMES / 2 },
} as const satisfies Record<string, { order: readonly Hobby[]; ahead: number }>;
export type Reader = keyof typeof TURNS;

/** O que o personagem faz neste quadro, e qual desenho mostra. */
export function poseAt(reader: Reader, frame: number): { hobby: Hobby; sheet: number } {
  const { order, ahead } = TURNS[reader];
  const time = Math.floor(frame + ahead) % ROUND;
  const hobby = order[Math.floor(time / HOBBY_FRAMES)];
  let left = time % HOBBY_FRAMES;
  const beats: readonly Beat[] = HOBBIES[hobby];
  return { hobby, sheet: beats.find(([frames]) => (left -= frames) < 0)![1] };
}
