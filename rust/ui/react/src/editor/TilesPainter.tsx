// Brush painter tab: brush size plus per-field values with an "ignore"
// option. Every change is pushed to Bevy, which does the actual painting.

import { useEffect, useState } from "react";
import { BevyStyle } from "bevy-react/jsx";
import { bevy, EditorSetBrush } from "../bevy";
import { Radio } from "../components/Radio";
import {
  BOOL_OPTIONS,
  CLIMATE_OPTIONS,
  LAND_FORM_OPTIONS,
  SEA_LEVEL_OPTIONS,
  SIZE_OPTIONS,
  withIgnore,
} from "./constants";

const DEFAULT_BRUSH: EditorSetBrush = {
  size: 1,
  seaLevel: null,
  landForm: null,
  climate: null,
  forest: null,
  wetlands: null,
};

export function TilesPainter() {
  const [brush, setBrush] = useState<EditorSetBrush>(DEFAULT_BRUSH);

  useEffect(() => {
    bevy.editor.setBrush(brush);
  }, [brush]);

  const patch = (fields: Partial<EditorSetBrush>) =>
    setBrush((current) => ({ ...current, ...fields }));

  return (
    <node style={panelStyle}>
      <Radio
        label="Brush size"
        options={SIZE_OPTIONS}
        value={brush.size}
        onChange={(size) => patch({ size })}
      />
      <Radio
        label="Sea level"
        options={withIgnore(SEA_LEVEL_OPTIONS)}
        value={brush.seaLevel}
        onChange={(seaLevel) => patch({ seaLevel })}
      />
      <Radio
        label="Land form"
        options={withIgnore(LAND_FORM_OPTIONS)}
        value={brush.landForm}
        onChange={(landForm) => patch({ landForm })}
      />
      <Radio
        label="Climate"
        options={withIgnore(CLIMATE_OPTIONS)}
        value={brush.climate}
        onChange={(climate) => patch({ climate })}
      />
      <Radio
        label="Forest"
        options={withIgnore(BOOL_OPTIONS)}
        value={brush.forest}
        onChange={(forest) => patch({ forest })}
      />
      <Radio
        label="Wetlands"
        options={withIgnore(BOOL_OPTIONS)}
        value={brush.wetlands}
        onChange={(wetlands) => patch({ wetlands })}
      />
      <button
        style={resetStyle}
        hoverStyle={resetHoverStyle}
        onClick={() => setBrush(DEFAULT_BRUSH)}
      >
        <text style={resetTextStyle}>Reset</text>
      </button>
    </node>
  );
}

const panelStyle: BevyStyle = {
  flexDirection: "column",
  gap: 10,
};

const resetStyle: BevyStyle = {
  alignSelf: "flexStart",
  padding: { top: 4, bottom: 4, left: 12, right: 12 },
  borderRadius: 4,
  backgroundColor: "#45475a",
};

const resetHoverStyle: BevyStyle = {
  backgroundColor: "#89b4fa",
};

const resetTextStyle: BevyStyle = {
  color: "#cdd6f4",
  fontSize: 12,
};
