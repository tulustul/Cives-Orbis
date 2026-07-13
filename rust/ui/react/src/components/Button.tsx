// Gray gradient pill button, mirroring the TS Button
// (src/ui/components/Button.tsx): dark vertical gradient, white text, scales
// down on press. Callers pass a `style` to override sizing (menu buttons are
// wider than editor-option buttons).

import { BevyStyle } from "bevy-react/jsx";
import { Colors, FontSizes, Gradients } from "../theme";

type Props = {
  label: string;
  onClick: () => void;
  disabled?: boolean;
  /** Merged onto the button node (e.g. width, alignSelf). */
  style?: BevyStyle;
};

export function Button({ label, onClick, disabled, style }: Props) {
  return (
    <button
      style={{ ...baseStyle, ...style, ...(disabled ? disabledStyle : null) }}
      hoverStyle={disabled ? undefined : hoverStyle}
      pressStyle={disabled ? undefined : pressStyle}
      onClick={disabled ? () => {} : onClick}
    >
      <text style={textStyle}>{label}</text>
    </button>
  );
}

const baseStyle: BevyStyle = {
  height: 24,
  padding: { left: 12, right: 12 },
  flexDirection: "row",
  alignItems: "center",
  justifyContent: "center",
  borderRadius: 6,
  backgroundColor: Colors.buttonTo,
  backgroundGradient: Gradients.button,
};

const hoverStyle: BevyStyle = {
  backgroundGradient: Gradients.buttonHover,
};

const pressStyle: BevyStyle = {
  transform: { scale: 0.95 },
};

const disabledStyle: BevyStyle = {
  opacity: 0.4,
};

const textStyle: BevyStyle = {
  color: Colors.textLight,
  fontSize: FontSizes.xs,
  fontWeight: "semibold",
};
