// Single-cell tab: click a map cell, then edit its fields. Bevy pushes the
// clicked cell's values (and re-pushes them after every update), so this
// component never guesses map state.

import { useEffect, useState } from "react";
import { BevyStyle } from "bevy-react/jsx";
import { bevy, EditorCellSelected, EditorUpdateCell } from "../bevy";
import { Radio } from "../components/Radio";
import { Colors, FontSizes } from "../theme";
import {
  BOOL_OPTIONS,
  CLIMATE_OPTIONS,
  LAND_FORM_OPTIONS,
  SEA_LEVEL_OPTIONS,
} from "./constants";

export function TileEditor() {
  const [cell, setCell] = useState<EditorCellSelected | null>(null);

  useEffect(() => bevy.on("editor.cellSelected", setCell), []);

  if (!cell) {
    return <text style={hintStyle}>Click a cell on the map to edit it.</text>;
  }

  const update = (fields: Partial<EditorUpdateCell>) =>
    bevy.editor.updateCell({
      cell: cell.cell,
      seaLevel: null,
      landForm: null,
      climate: null,
      forest: null,
      wetlands: null,
      ...fields,
    });

  return (
    <node style={columnStyle}>
      <text style={coordsStyle}>{`Cell ${cell.cell}`}</text>
      <node style={palettesStyle}>
        <Radio
          label="Sea level"
          options={SEA_LEVEL_OPTIONS}
          value={cell.seaLevel}
          onChange={(seaLevel) => update({ seaLevel })}
        />
        <Radio
          label="Land form"
          options={LAND_FORM_OPTIONS}
          value={cell.landForm}
          onChange={(landForm) => update({ landForm })}
        />
        <Radio
          label="Climate"
          options={CLIMATE_OPTIONS}
          value={cell.climate}
          onChange={(climate) => update({ climate })}
        />
        <Radio
          label="Forest"
          options={BOOL_OPTIONS}
          value={cell.forest}
          onChange={(forest) => update({ forest })}
        />
        <Radio
          label="Wetlands"
          options={BOOL_OPTIONS}
          value={cell.wetlands}
          onChange={(wetlands) => update({ wetlands })}
        />
      </node>
    </node>
  );
}

const columnStyle: BevyStyle = {
  flexDirection: "column",
  gap: 8,
};

const palettesStyle: BevyStyle = {
  flexDirection: "row",
  alignItems: "flexStart",
  gap: 12,
};

const coordsStyle: BevyStyle = {
  color: Colors.textDark,
  fontSize: FontSizes.sm,
  fontWeight: "bold",
};

const hintStyle: BevyStyle = {
  color: Colors.textMuted,
  fontSize: FontSizes.sm,
};
