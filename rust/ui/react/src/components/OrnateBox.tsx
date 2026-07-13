// Ornate parchment panel frame, a port of the TS OrnateBox
// (src/ui/components/OrnateBox.tsx). Back-to-front: a tiled parchment
// background, a radial vignette, the caller's content, then a 9-slice image
// border on top. The background/vignette/border all absolutely fill the box
// and pass pointer input through, so only the content is interactive.
//
// Two variants mirror the TS `borderType`: "small" (the thin frame used for
// HUD chrome) and "regular" (the big ornate frame used for the main menu).

import { PropsWithChildren } from "react";
import { BevyStyle, ImageMode } from "bevy-react/jsx";
import { Gradients, Shadows } from "../theme";

type Variant = "small" | "regular";

type Props = PropsWithChildren<{
  variant?: Variant;
  /** Merged onto the outer container (positioning, width, etc.). */
  style?: BevyStyle;
  /** Merged onto the content wrapper (padding, layout). */
  contentStyle?: BevyStyle;
}>;

// Per-variant frame geometry. `border` is the 9-slice inset in source pixels;
// `maxCornerScale` renders those corners at `border * scale` logical px
// (matching the TS `border-width`); `radius` rounds the parchment to tuck
// under the frame. modal-small-2.png is 256px/slice-120 → 12px corners;
// modal.png is 256px/slice-105 → ~70px corners.
const FRAMES: Record<
  Variant,
  { src: string; border: number; maxCornerScale: number; radius: number }
> = {
  small: {
    src: "ui/modal-small-2.png",
    border: 120,
    maxCornerScale: 0.1,
    radius: 20,
  },
  regular: {
    src: "ui/modal.png",
    border: 105,
    maxCornerScale: 0.667,
    radius: 70,
  },
};

export function OrnateBox({
  children,
  variant = "small",
  style,
  contentStyle,
}: Props) {
  const frame = FRAMES[variant];
  // The parchment/vignette are rounded to the frame's radius so they never
  // poke out past the ornate border's corners. NOTE: the parchment must use
  // `imageMode="stretch"`, not `tiled` — Bevy renders tiled/sliced images via
  // the texture-slice pipeline, which ignores `border_radius`, so a tiled bg
  // would keep sharp corners and overflow the frame. Only the standard image
  // path (Stretch/Auto) applies the rounded-corner clip. (The container's
  // `overflow: clip` is a rectangular clip, so it can't round the corners
  // either.) The parchment texture is near-uniform, so stretching is invisible.
  const fill: BevyStyle = { ...fillStyle, borderRadius: frame.radius };
  const frameMode: ImageMode = {
    type: "sliced",
    border: frame.border,
    maxCornerScale: frame.maxCornerScale,
  };

  return (
    <node style={{ ...containerStyle, borderRadius: frame.radius, ...style }}>
      <image src="ui/modal-bg.png" imageMode="stretch" style={{ ...fill }} />
      <node style={{ ...fill, ...vignetteStyle }} />
      <node style={{ ...contentBaseStyle, ...contentStyle }}>{children}</node>
      <image src={frame.src} imageMode={frameMode} style={fillStyle} />
    </node>
  );
}

const containerStyle: BevyStyle = {
  positionType: "relative",
  overflowX: "clip",
  overflowY: "clip",
  boxShadow: Shadows.panel,
};

const fillStyle: BevyStyle = {
  positionType: "absolute",
  left: 0,
  right: 0,
  top: 0,
  bottom: 0,
  // Only the content wrapper is interactive; the frame/bg/vignette never eat
  // clicks meant for it.
  focusPolicy: "pass",
};

const vignetteStyle: BevyStyle = {
  backgroundGradient: Gradients.vignette,
};

const contentBaseStyle: BevyStyle = {
  positionType: "relative",
  flexDirection: "column",
};
