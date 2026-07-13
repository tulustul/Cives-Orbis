// Shared parchment/amber theme, mirroring the TypeScript original
// (src/ui/index.css tokens + component Tailwind classes) and structured like
// the bevy-react demos theme: grouped `as const` sets referenced as
// `Colors.textDark`, `Gradients.button`, etc., so the whole UI shares one
// tunable palette.

import type { BoxShadow, Gradient, ScrollbarStyle } from "bevy-react/jsx";

export const Colors = {
  // selection / toggles (TS `--color-success`)
  success: "#29aa3a",
  successSelected: "#29aa3a80", // selected option (bg-success/50)
  successHover: "#29aa3a26", // hovered option (bg-success/15)

  // text (TS `--color-dark`, `text-dark`)
  textDark: "#583c01",
  textMuted: "#8a6a2a", // hints / placeholders
  textLight: "#fef3c7", // on dark/green fills (amber-100)

  // amber surfaces
  amberCard: "#fef3c766", // palette-card fill (bg-amber-100/40)
  amber200: "#fde68a", // idle tab underline
  amber400: "#fbbf24", // tab underline hover
  amber600: "#d97706", // active tab underline

  borderDark: "#583c0155", // header divider / scrollbar thumb
  switchOff: "#00000033", // toggle "off" fill (bg-black/20)
  scrim: "#1e1e2ecc", // dark wash behind the main menu
  shadow: "#000000",
  transparent: "#00000000",

  // gray gradient button stops (TS from-gray-600 to-gray-700)
  buttonFrom: "#4b5563",
  buttonTo: "#374151",
  buttonHoverFrom: "#6b7280",
  buttonHoverTo: "#4b5563",

  // ornate vignette stops
  vignetteMid: "#0000001a", // rgba(0,0,0,.1)
  vignetteEdge: "#00000066", // rgba(0,0,0,.4)
} as const;

// --- Gradient presets -------------------------------------------------------
// Built from the palette above so the whole app shares one tunable set.

const linear = (angle: number, ...colors: string[]): Gradient => ({
  type: "linear",
  angle,
  stops: colors.map((color) => ({ color })),
});

export const Gradients = {
  // gray pill button (TS `bg-linear-to-b`, top → bottom = 180deg)
  button: linear(180, Colors.buttonFrom, Colors.buttonTo),
  buttonHover: linear(180, Colors.buttonHoverFrom, Colors.buttonHoverTo),
  // ornate panel vignette (needs positioned stops)
  vignette: {
    type: "radial",
    stops: [
      { color: Colors.transparent, position: "0%" },
      { color: Colors.vignetteMid, position: "50%" },
      { color: Colors.vignetteEdge, position: "100%" },
    ],
  } satisfies Gradient,
} as const;

export const Scrollbar: ScrollbarStyle = {
  thickness: 6,
  thumb: { backgroundColor: Colors.borderDark, borderRadius: 3 },
};

export const Shadows = {
  // panel drop shadow (TS `drop-shadow(0 4px 6px black)`)
  panel: { color: Colors.shadow, yOffset: 4, blurRadius: 6 } satisfies BoxShadow,
  // subtle light text highlight (bevy-react textShadow has no blur radius)
  text: { color: "#fff5", offsetX: 0, offsetY: 1 },
} as const;

export const Fonts = {
  // ornate display font for titles (registered on the Rust side as this name);
  // body text uses the app default (Montserrat). Mirrors TS `--font-serif`.
  serif: "Cinzel Decorative",
} as const;

export const FontSizes = {
  xs: 12,
  sm: 13,
  md: 14,
  lg: 16,
  xl: 20,
  xxl: 22,
  title: 24,
} as const;
