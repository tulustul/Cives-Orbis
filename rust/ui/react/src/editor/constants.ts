// Option lists for the editor radio groups, built from the generated enum
// unions in bevy.ts so they can never drift from the Rust definitions.

import type { Climate, LandForm, SeaLevel } from "../bevy";

export type Choice<T> = { label: string; value: T };

const IGNORE = { label: "ignore", value: null };

export const SEA_LEVEL_OPTIONS: Choice<SeaLevel>[] = [
  { label: "none", value: "None" },
  { label: "shallow", value: "Shallow" },
  { label: "deep", value: "Deep" },
];

export const LAND_FORM_OPTIONS: Choice<LandForm>[] = [
  { label: "plains", value: "Plains" },
  { label: "hills", value: "Hills" },
  { label: "mountains", value: "Mountains" },
];

export const CLIMATE_OPTIONS: Choice<Climate>[] = [
  { label: "tropical", value: "Tropical" },
  { label: "savanna", value: "Savanna" },
  { label: "desert", value: "Desert" },
  { label: "temperate", value: "Temperate" },
  { label: "tundra", value: "Tundra" },
  { label: "arctic", value: "Arctic" },
];

export const BOOL_OPTIONS: Choice<boolean>[] = [
  { label: "no", value: false },
  { label: "yes", value: true },
];

export const SIZE_OPTIONS: Choice<number>[] = [1, 2, 3, 5, 7, 10, 15].map(
  (size) => ({ label: `${size}x${size}`, value: size }),
);

export function withIgnore<T>(options: Choice<T>[]): Choice<T | null>[] {
  return [IGNORE as Choice<T | null>, ...options];
}
