// New-game presets, mirroring the TS original (src/ui/gameMenu/NewGameMenu.tsx).
// Module-level constants so Radio's identity check matches the selected size.

import type { Choice } from "../components/Radio";

export type MapSize = { width: number; height: number };

export const MAP_SIZE_OPTIONS: Choice<MapSize>[] = [
  { label: "Tiny", value: { width: 30, height: 20 } },
  { label: "Small", value: { width: 50, height: 35 } },
  { label: "Medium", value: { width: 80, height: 55 } },
  { label: "Large", value: { width: 130, height: 80 } },
  { label: "Huge", value: { width: 200, height: 140 } },
];

export const DEFAULT_MAP_SIZE = MAP_SIZE_OPTIONS[2].value;

/** The generator's coastline knob: higher = more ocean. */
export const SEA_LEVEL_OPTIONS: Choice<number>[] = [
  { label: "Very low", value: -0.3 },
  { label: "Low", value: -0.1 },
  { label: "Medium", value: 0 },
  { label: "High", value: 0.1 },
  { label: "Very high", value: 0.2 },
];

export const DEFAULT_SEA_LEVEL = 0;
