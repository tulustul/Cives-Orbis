// Pill toggle, mirroring the TS Switch (src/ui/components/Switch.tsx): green
// when on, dark-translucent when off, light amber label throughout.

import { BevyStyle } from "bevy-react/jsx";
import { Colors, FontSizes } from "../theme";

type Props = {
  label: string;
  checked: boolean;
  onChange: () => void;
};

export function Toggle({ label, checked, onChange }: Props) {
  return (
    <button
      style={{
        ...baseStyle,
        backgroundColor: checked ? Colors.success : Colors.switchOff,
      }}
      onClick={onChange}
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
};

const textStyle: BevyStyle = {
  color: Colors.textLight,
  fontSize: FontSizes.xs,
  fontWeight: "semibold",
};
