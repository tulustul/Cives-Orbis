// Generic radio group rendered as a "palette column" card, mirroring the TS
// Radio (src/ui/components/Radio.tsx): a translucent amber card with a bold
// centered header and a scrollable list of options; the selected option is
// tinted green, hover a fainter green. (Keeps the `Radio`/`Choice` names so
// every editor/menu call site is unchanged — only the visuals differ.)

import { BevyStyle } from "bevy-react/jsx";
import { Colors, FontSizes, Scrollbar } from "../theme";

export type Choice<T> = { label: string; value: T };

export function Radio<T>({
  label,
  options,
  value,
  onChange,
}: {
  label: string;
  options: Choice<T>[];
  value: T;
  onChange: (value: T) => void;
}) {
  return (
    <node style={cardStyle}>
      <text style={labelStyle}>{label}</text>
      <node style={optionsStyle}>
        {options.map((option) => (
          <button
            key={option.label}
            style={option.value === value ? selectedStyle : optionStyle}
            hoverStyle={hoverStyle}
            onClick={() => onChange(option.value)}
          >
            <text style={optionTextStyle}>{option.label}</text>
          </button>
        ))}
      </node>
    </node>
  );
}

const cardStyle: BevyStyle = {
  flexDirection: "column",
  minWidth: 120,
  maxHeight: 250,
  borderRadius: 8,
  backgroundColor: Colors.amberCard,
  overflowX: "clip",
  overflowY: "clip",
};

const labelStyle: BevyStyle = {
  color: Colors.textDark,
  fontSize: FontSizes.md,
  fontWeight: "bold",
  textAlign: "center",
  padding: { top: 4, bottom: 4, left: 12, right: 12 },
  border: { bottom: 2 },
  borderColor: Colors.borderDark,
};

const optionsStyle: BevyStyle = {
  flexDirection: "column",
  overflowY: "scroll",
  scrollbar: Scrollbar,
};

const optionStyle: BevyStyle = {
  justifyContent: "center",
  padding: { top: 4, bottom: 4, left: 8, right: 8 },
};

const selectedStyle: BevyStyle = {
  ...optionStyle,
  backgroundColor: Colors.successSelected,
};

const hoverStyle: BevyStyle = {
  backgroundColor: Colors.successHover,
};

const optionTextStyle: BevyStyle = {
  color: Colors.textDark,
  fontSize: FontSizes.xs,
  fontWeight: "semibold",
  textAlign: "center",
};
