/** Folhas de quadros em `static/img/beach`, lado a lado e com fundo transparente. Medidas em pixels do desenho. */
export interface Sprite { width: number; height: number; shadow: number }

export const SPRITES = {
  "octo": { width: 50, height: 48, shadow: 30 },
  "crab": { width: 44, height: 31, shadow: 28 },
  "muse": { width: 38, height: 44, shadow: 22 },
  "dot-cloud": { width: 28, height: 28, shadow: 18 },
  "dot-frog": { width: 28, height: 28, shadow: 18 },
  "dot-pear": { width: 28, height: 28, shadow: 18 },
  "dot-heart": { width: 28, height: 28, shadow: 18 },
  "ball": { width: 11, height: 11, shadow: 6 },
  "grok-black": { width: 26, height: 28, shadow: 16 },
  "grok-purple": { width: 26, height: 28, shadow: 16 },
  "sand": { width: 34, height: 30, shadow: 0 },
} satisfies Record<string, Sprite>;

export type SpriteName = keyof typeof SPRITES;
export type Mode = "light" | "dark";
export type Sheets = Map<string, HTMLImageElement>;

/** As construções são de areia, então têm uma folha para cada modo. */
export const sheetOf = (sprite: SpriteName, mode: Mode) => (sprite === "sand" ? `sand-${mode}` : sprite);

export async function loadSheets(): Promise<Sheets> {
  const names = Object.keys(SPRITES).flatMap((name) => (name === "sand" ? ["sand-light", "sand-dark"] : [name]));
  return new Map(await Promise.all(names.map(async (name): Promise<[string, HTMLImageElement]> => {
    const image = new Image();
    image.src = `/static/img/beach/${name}.png`;
    await image.decode();
    return [name, image];
  })));
}
