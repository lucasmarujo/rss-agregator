import type { ACTS } from "./acts.ts";
import type { Point, Route } from "./route.ts";

/** De onde se mede o x: da borda da tela ou da beira da água, que muda de lugar com a largura. */
type From = "left" | "shore";

/** Quem aparece numa cena, onde fica e que tamanho tem. As posições são em pixels do desenho. */
export interface Cast {
  /** Quantos pixels da tela vale um pixel do desenho. `unit` é o tamanho do texto da cena: 1 numa tela de 1440px. */
  pixel: (unit: number) => number;
  /** `besideButton`: anda para a direita quando o botão da manchete chega perto do primeiro do grupo. */
  groups: readonly { act: keyof typeof ACTS; at: Point; from: From; besideButton?: boolean }[];
  routes: readonly (Route & { along: From })[];
}

const wide = (size: number) => (unit: number) => size * unit;

/** O tamanho do texto numa tela alta o bastante. Em telas baixas, a Orla usa um menor. */
export const unitFor = (width: number) => Math.min(width / 1440, 1.15);

/** Orla em telas largas: as posições dos vídeos. */
const ORLA_WIDE: Cast = {
  pixel: wide(2.5),
  groups: [
    { act: "builders", at: [231, 258], from: "left" },
    { act: "muse", at: [232, 318], from: "left", besideButton: true },
    { act: "dots", at: [95, 320], from: "left", besideButton: true },
  ],
  routes: [
    {
      sprite: "octo", along: "left", enter: -177, from: [171, -7],
      legs: [
        { to: [259, 149], frames: 86 }, { rest: "read", frames: 47 },
        { to: [332, 247], frames: 54 }, { rest: "read", frames: 36 },
        { to: [408, 375], frames: 65 },
      ],
    },
    {
      // Passa entre Octo e a água.
      sprite: "crab", along: "shore", enter: -50, from: [146, -7],
      legs: [
        { to: [194, 134], frames: 54 }, { rest: "look", frames: 24 },
        { to: [252, 215], frames: 32 }, { rest: "news", frames: 35 },
        { to: [377, 374], frames: 47 },
      ],
    },
  ],
};

/** Nas telas menores o texto fica fora da cena, e a areia vira um triângulo ao lado da onda. */
const ORLA_MEDIUM: Cast = {
  pixel: () => 1.75,
  groups: [
    { act: "builders", at: [12, 92], from: "left" },
    { act: "dots", at: [6, 174], from: "left" },
  ],
  routes: [
    {
      sprite: "octo", along: "shore", enter: -80, from: [106, -6],
      legs: [{ to: [163, 104], frames: 66 }, { rest: "read", frames: 60 }, { to: [232, 246], frames: 78 }],
    },
    {
      sprite: "crab", along: "shore", enter: 72, from: [106, -6],
      legs: [{ to: [154, 90], frames: 44 }, { rest: "news", frames: 46 }, { to: [232, 246], frames: 60 }],
    },
  ],
};

const ORLA_SMALL: Cast = {
  pixel: () => 1.5,
  groups: [],
  routes: [
    {
      sprite: "octo", along: "shore", enter: -80, from: [176, -6],
      legs: [{ to: [218, 112], frames: 66 }, { rest: "read", frames: 60 }, { to: [264, 262], frames: 84 }],
    },
    {
      sprite: "crab", along: "shore", enter: 72, from: [176, -6],
      legs: [{ to: [212, 96], frames: 44 }, { rest: "news", frames: 46 }, { to: [264, 262], frames: 66 }],
    },
  ],
};

/** Jornal em telas largas: a areia livre é a faixa entre as abas e a folha, mais baixa e comprida. */
const JORNAL_WIDE: Cast = {
  pixel: wide(2),
  groups: [
    { act: "builders", at: [64, 133], from: "shore" },
    { act: "muse", at: [74, 179], from: "shore" },
    { act: "dots", at: [14, 177], from: "left" },
  ],
  routes: [
    {
      sprite: "octo", along: "shore", enter: -85, from: [122, -5],
      legs: [{ to: [213, 115], frames: 72 }, { rest: "read", frames: 62 }, { to: [304, 238], frames: 74 }],
    },
    {
      sprite: "crab", along: "left", enter: -70, from: [-24, 92],
      legs: [
        { to: [70, 98], frames: 56 }, { rest: "look", frames: 30 },
        { to: [150, 92], frames: 48 }, { rest: "news", frames: 50 },
        { to: [-24, 98], frames: 96 },
      ],
    },
  ],
};

/** A folha começa antes do fim da cena, então a areia do Jornal é um pouco mais baixa que a da Orla. */
const JORNAL_MEDIUM: Cast = {
  pixel: () => 1.75,
  groups: [
    { act: "builders", at: [12, 78], from: "left" },
    { act: "dots", at: [6, 160], from: "left" },
  ],
  routes: [
    {
      sprite: "octo", along: "shore", enter: -80, from: [112, -6],
      legs: [{ to: [168, 92], frames: 60 }, { rest: "read", frames: 62 }, { to: [232, 222], frames: 78 }],
    },
    {
      sprite: "crab", along: "shore", enter: 72, from: [112, -6],
      legs: [{ to: [159, 78], frames: 40 }, { rest: "news", frames: 48 }, { to: [232, 222], frames: 62 }],
    },
  ],
};

const JORNAL_SMALL: Cast = {
  pixel: () => 1.5,
  groups: [],
  routes: [
    {
      sprite: "octo", along: "shore", enter: -80, from: [184, -6],
      legs: [{ to: [222, 100], frames: 62 }, { rest: "read", frames: 60 }, { to: [262, 236], frames: 82 }],
    },
    {
      sprite: "crab", along: "shore", enter: 72, from: [184, -6],
      legs: [{ to: [216, 84], frames: 40 }, { rest: "news", frames: 48 }, { to: [262, 236], frames: 66 }],
    },
  ],
};

const CASTS = {
  orla: { wide: ORLA_WIDE, medium: ORLA_MEDIUM, small: ORLA_SMALL },
  jornal: { wide: JORNAL_WIDE, medium: JORNAL_MEDIUM, small: JORNAL_SMALL },
};
export type Style = keyof typeof CASTS;

export const castFor = (style: Style, width: number): Cast => CASTS[style][width > 1100 ? "wide" : width > 640 ? "medium" : "small"];
