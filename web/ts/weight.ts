export const MAX_WEIGHT = 40;

/** Deixa o peso entre 0 e 40, sem casas decimais. */
export const clampWeight = (weight: number) => Math.min(MAX_WEIGHT, Math.max(0, Math.round(weight) || 0));
