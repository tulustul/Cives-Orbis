// Generic radio group (bevy-react has no radio primitive).

import { BevyStyle } from "bevy-react/jsx";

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
    <node style={rowStyle}>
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

const rowStyle: BevyStyle = {
  flexDirection: "column",
  gap: 4,
};

const labelStyle: BevyStyle = {
  color: "#a6adc8",
  fontSize: 12,
  fontWeight: "bold",
};

const optionsStyle: BevyStyle = {
  flexDirection: "row",
  flexWrap: "wrap",
  gap: 4,
};

const optionStyle: BevyStyle = {
  padding: { top: 3, bottom: 3, left: 8, right: 8 },
  borderRadius: 4,
  backgroundColor: "#313244",
};

const selectedStyle: BevyStyle = {
  ...optionStyle,
  backgroundColor: "#5a7fd6",
};

const hoverStyle: BevyStyle = {
  backgroundColor: "#89b4fa",
};

const optionTextStyle: BevyStyle = {
  color: "#cdd6f4",
  fontSize: 12,
};
