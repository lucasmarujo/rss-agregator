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
  /** Quantos quadros quem anda na areia leva para descer. Os dois usam o mesmo tempo, para nunca se encontrarem. */
  walk: number;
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
  walk: 132,
  routes: [
    { sprite: "octo", along: "left", from: [262, 96], to: [332, 247], rests: ["read", "read"], late: 0 },
    { sprite: "crab", along: "shore", from: [181, 96], to: [252, 215], rests: ["look", "news"], late: 10 },
  ],
};

/** Nas telas menores o texto fica fora da cena, e a areia vira um triângulo ao lado da onda. */
const ORLA_MEDIUM: Cast = {
  pixel: () => 1.75,
  groups: [
    { act: "builders", at: [12, 92], from: "left" },
    { act: "dots", at: [6, 174], from: "left" },
  ],
  walk: 84,
  routes: [
    { sprite: "octo", along: "shore", from: [165, 105], to: [208, 186], rests: ["read", "read"], late: 0 },
    { sprite: "crab", along: "shore", from: [132, 40], to: [165, 110], rests: ["look", "news"], late: 10 },
  ],
};

const ORLA_SMALL: Cast = {
  pixel: () => 1.5,
  groups: [],
  walk: 84,
  routes: [
    { sprite: "octo", along: "shore", from: [216, 105], to: [243, 195], rests: ["read", "read"], late: 0 },
    { sprite: "crab", along: "shore", from: [192, 40], to: [218, 115], rests: ["look", "news"], late: 10 },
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
  walk: 108,
  routes: [
    { sprite: "octo", along: "shore", from: [199, 98], to: [250, 170], rests: ["read", "read"], late: 0 },
    { sprite: "crab", along: "left", from: [30, 92], to: [150, 96], rests: ["look", "news"], late: 10 },
  ],
};

/** A folha começa antes do fim da cena, então a areia do Jornal é um pouco mais baixa que a da Orla. */
const JORNAL_MEDIUM: Cast = {
  pixel: () => 1.75,
  groups: [
    { act: "builders", at: [12, 78], from: "left" },
    { act: "dots", at: [6, 160], from: "left" },
  ],
  walk: 72,
  routes: [
    { sprite: "octo", along: "shore", from: [170, 96], to: [204, 162], rests: ["read", "read"], late: 0 },
    { sprite: "crab", along: "shore", from: [138, 40], to: [166, 92], rests: ["look", "news"], late: 10 },
  ],
};

const JORNAL_SMALL: Cast = {
  pixel: () => 1.5,
  groups: [],
  walk: 72,
  routes: [
    { sprite: "octo", along: "shore", from: [221, 98], to: [245, 180], rests: ["read", "read"], late: 0 },
    { sprite: "crab", along: "shore", from: [201, 40], to: [222, 100], rests: ["look", "news"], late: 10 },
  ],
};

const CASTS = {
  orla: { wide: ORLA_WIDE, medium: ORLA_MEDIUM, small: ORLA_SMALL },
  jornal: { wide: JORNAL_WIDE, medium: JORNAL_MEDIUM, small: JORNAL_SMALL },
};
export type Style = keyof typeof CASTS;

export const castFor = (style: Style, width: number): Cast => CASTS[style][width > 1100 ? "wide" : width > 640 ? "medium" : "small"];
