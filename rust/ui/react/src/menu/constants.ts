// New-game presets. Sizes are in grid cells of the spherical world (the old
// rectangular width x height presets mapped to roughly the same tile counts).
// Module-level constants so Radio's identity check matches the selected size.

import type { Choice } from "../components/Radio";

export const MAP_SIZE_OPTIONS: Choice<number>[] = [
  { label: "Tiny", value: 1_000 },
  { label: "Small", value: 2_000 },
  { label: "Medium", value: 5_000 },
  { label: "Large", value: 10_000 },
  { label: "Huge", value: 25_000 },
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
