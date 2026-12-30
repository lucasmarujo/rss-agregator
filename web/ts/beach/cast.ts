import type { ACTS } from "./acts.ts";
import type { Entrance, Reader } from "./poses.ts";

/** Onde os pés tocam o chão, em pixels do desenho. */
type Point = readonly [x: number, y: number];

/** De onde se mede o x: da borda da tela ou da beira da água, que muda de lugar com a largura. */
type From = "left" | "shore";

/** Quem aparece numa cena, onde fica e que tamanho tem. As posições são em pixels do desenho. */
export interface Cast {
  /** Quantos pixels da tela vale um pixel do desenho. `unit` é o tamanho do texto da cena: 1 numa tela de 1440px. */
  pixel: (unit: number) => number;
  groups: readonly { act: keyof typeof ACTS; at: Point; from: From }[];
  /** Octo e o caranguejo: onde param e como entram. Aqui o x é o meio do personagem. */
  readers: readonly { sprite: Reader; at: Point; from: From; entrance: Entrance }[];
}

const wide = (size: number) => (unit: number) => size * unit;

/** O tamanho do texto numa tela alta o bastante. Em telas baixas, a Orla usa um menor. */
export const unitFor = (width: number) => Math.min(width / 1440, 1.15);

/** Orla em telas largas: as posições dos vídeos. */
const ORLA_WIDE: Cast = {
  pixel: wide(2.5),
  groups: [
    { act: "builders", at: [231, 258], from: "left" },
    { act: "muse", at: [232, 318], from: "left" },
    { act: "dots", at: [70, 320], from: "left" },
  ],
  readers: [
    { sprite: "octo", at: [332, 247], from: "left", entrance: { from: 224, walk: 120, late: 0 } },
    { sprite: "crab", at: [252, 215], from: "shore", entrance: { from: 122, walk: 100, late: 45 } },
  ],
};

/** Nas telas menores o texto fica fora da cena, e a areia vira um triângulo ao lado da onda. */
const ORLA_MEDIUM: Cast = {
  pixel: () => 1.75,
  groups: [
    { act: "builders", at: [12, 92], from: "left" },
    { act: "dots", at: [6, 174], from: "left" },
  ],
  readers: [
    { sprite: "octo", at: [208, 186], from: "shore", entrance: { from: 108, walk: 96, late: 0 } },
    { sprite: "crab", at: [165, 110], from: "shore", entrance: { from: 111, walk: 72, late: 56 } },
  ],
};

const ORLA_SMALL: Cast = {
  pixel: () => 1.5,
  groups: [],
  readers: [
    { sprite: "octo", at: [243, 195], from: "shore", entrance: { from: 183, walk: 96, late: 0 } },
    { sprite: "crab", at: [218, 115], from: "shore", entrance: { from: 177, walk: 72, late: 56 } },
  ],
};

/** Jornal em telas largas: a areia livre é a faixa entre as abas e a folha, mais baixa e comprida. */
const JORNAL_WIDE: Cast = {
  pixel: wide(2),
  groups: [
    { act: "builders", at: [64, 133], from: "shore" },
    { act: "muse", at: [74, 179], from: "shore" },
    { act: "dots", at: [6, 177], from: "left" },
  ],
  readers: [
    { sprite: "octo", at: [250, 170], from: "shore", entrance: { from: 128, walk: 90, late: 0 } },
    { sprite: "crab", at: [150, 98], from: "left", entrance: { from: 104, walk: 72, late: 55 } },
  ],
};

/** A folha começa antes do fim da cena, então a areia do Jornal é um pouco mais baixa que a da Orla. */
const JORNAL_MEDIUM: Cast = {
  pixel: () => 1.75,
  groups: [
    { act: "builders", at: [12, 78], from: "left" },
    { act: "dots", at: [6, 160], from: "left" },
  ],
  readers: [
    { sprite: "octo", at: [204, 162], from: "shore", entrance: { from: 118, walk: 88, late: 0 } },
    { sprite: "crab", at: [166, 92], from: "shore", entrance: { from: 114, walk: 64, late: 62 } },
  ],
};

const JORNAL_SMALL: Cast = {
  pixel: () => 1.5,
  groups: [],
  readers: [
    { sprite: "octo", at: [245, 180], from: "shore", entrance: { from: 191, walk: 92, late: 0 } },
    { sprite: "crab", at: [222, 100], from: "shore", entrance: { from: 186, walk: 66, late: 62 } },
  ],
};

const CASTS = {
  orla: { wide: ORLA_WIDE, medium: ORLA_MEDIUM, small: ORLA_SMALL },
  jornal: { wide: JORNAL_WIDE, medium: JORNAL_MEDIUM, small: JORNAL_SMALL },
};
export type Style = keyof typeof CASTS;

export const castFor = (style: Style, width: number): Cast => CASTS[style][width > 1100 ? "wide" : width > 640 ? "medium" : "small"];
