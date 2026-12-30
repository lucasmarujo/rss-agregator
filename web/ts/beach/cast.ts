import type { ACTS } from "./acts.ts";
import { onStage, type Pace, type Point, type Route } from "./route.ts";

/** De onde se mede o x: da borda da tela ou da beira da água, que muda de lugar com a largura. */
type From = "left" | "shore";

/** Quem aparece numa cena, onde fica e que tamanho tem. As posições são em pixels do desenho. */
export interface Cast extends Pace {
  /** Quantos pixels da tela vale um pixel do desenho. `unit` é o tamanho do texto da cena: 1 numa tela de 1440px. */
  pixel: (unit: number) => number;
  groups: readonly { act: keyof typeof ACTS; at: Point; from: From }[];
  routes: readonly (Route & { along: From })[];
}

const wide = (size: number) => (unit: number) => size * unit;

/** O tamanho do texto numa tela alta o bastante. Em telas baixas, a Orla usa um menor. */
export const unitFor = (width: number) => Math.min(width / 1440, 1.15);

/** Entre um passeio e outro, os dois ficam dois segundos fora da cena. */
const SHORT_AWAY = 24;
/** Nas telas menores só cabe um na areia: enquanto um passeia, o outro espera fora da cena. */
const takingTurns = (walk: number): Pace => ({ walk, away: onStage(walk) });

/** Orla em telas largas: as posições dos vídeos. */
const ORLA_WIDE: Cast = {
  pixel: wide(2.5),
  groups: [
    { act: "builders", at: [231, 258], from: "left" },
    { act: "muse", at: [232, 318], from: "left" },
    { act: "dots", at: [70, 320], from: "left" },
  ],
  walk: 216,
  away: SHORT_AWAY,
  routes: [
    { sprite: "octo", along: "left", from: 224, to: [332, 247], late: 0 },
    { sprite: "crab", along: "shore", from: 122, to: [252, 215], late: 10 },
  ],
};

/** Nas telas menores o texto fica fora da cena, e a areia vira um triângulo ao lado da onda. */
const ORLA_MEDIUM: Cast = {
  pixel: () => 1.75,
  groups: [
    { act: "builders", at: [12, 92], from: "left" },
    { act: "dots", at: [6, 174], from: "left" },
  ],
  ...takingTurns(156),
  routes: [
    { sprite: "octo", along: "shore", from: 108, to: [208, 186], late: 0 },
    { sprite: "crab", along: "shore", from: 111, to: [165, 110], late: onStage(156) },
  ],
};

const ORLA_SMALL: Cast = {
  pixel: () => 1.5,
  groups: [],
  ...takingTurns(156),
  routes: [
    { sprite: "octo", along: "shore", from: 183, to: [243, 195], late: 0 },
    { sprite: "crab", along: "shore", from: 177, to: [218, 115], late: onStage(156) },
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
  walk: 150,
  away: SHORT_AWAY,
  routes: [
    { sprite: "octo", along: "shore", from: 128, to: [250, 170], late: 0 },
    { sprite: "crab", along: "left", from: 104, to: [150, 98], late: 10 },
  ],
};

/** A folha começa antes do fim da cena, então a areia do Jornal é um pouco mais baixa que a da Orla. */
const JORNAL_MEDIUM: Cast = {
  pixel: () => 1.75,
  groups: [
    { act: "builders", at: [12, 78], from: "left" },
    { act: "dots", at: [6, 160], from: "left" },
  ],
  ...takingTurns(132),
  routes: [
    { sprite: "octo", along: "shore", from: 118, to: [204, 162], late: 0 },
    { sprite: "crab", along: "shore", from: 114, to: [166, 92], late: onStage(132) },
  ],
};

const JORNAL_SMALL: Cast = {
  pixel: () => 1.5,
  groups: [],
  ...takingTurns(132),
  routes: [
    { sprite: "octo", along: "shore", from: 191, to: [245, 180], late: 0 },
    { sprite: "crab", along: "shore", from: 186, to: [222, 100], late: onStage(132) },
  ],
};

const CASTS = {
  orla: { wide: ORLA_WIDE, medium: ORLA_MEDIUM, small: ORLA_SMALL },
  jornal: { wide: JORNAL_WIDE, medium: JORNAL_MEDIUM, small: JORNAL_SMALL },
};
export type Style = keyof typeof CASTS;

export const castFor = (style: Style, width: number): Cast => CASTS[style][width > 1100 ? "wide" : width > 640 ? "medium" : "small"];
