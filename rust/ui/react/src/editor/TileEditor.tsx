// Single-tile tab: click a map tile, then edit its fields. Bevy pushes the
// clicked tile's values (and re-pushes them after every update), so this
// component never guesses map state.

import { useEffect, useState } from "react";
import { BevyStyle } from "bevy-react/jsx";
import { bevy, EditorTileSelected, EditorUpdateTile } from "../bevy";
import { Radio } from "../components/Radio";
import {
  BOOL_OPTIONS,
  CLIMATE_OPTIONS,
  LAND_FORM_OPTIONS,
  SEA_LEVEL_OPTIONS,
} from "./constants";

export function TileEditor() {
  const [tile, setTile] = useState<EditorTileSelected | null>(null);

  useEffect(() => bevy.on("editor.tileSelected", setTile), []);

  if (!tile) {
    return <text style={hintStyle}>Click a tile on the map to edit it.</text>;
  }

  const update = (fields: Partial<EditorUpdateTile>) =>
    bevy.editor.updateTile({
      x: tile.x,
      y: tile.y,
      seaLevel: null,
      landForm: null,
      climate: null,
      forest: null,
      wetlands: null,
      ...fields,
    });

  return (
    <node style={panelStyle}>
      <text style={coordsStyle}>{`Tile ${tile.x}, ${tile.y}`}</text>
      <Radio
        label="Sea level"
        options={SEA_LEVEL_OPTIONS}
        value={tile.seaLevel}
        onChange={(seaLevel) => update({ seaLevel })}
      />
      <Radio
        label="Land form"
        options={LAND_FORM_OPTIONS}
        value={tile.landForm}
        onChange={(landForm) => update({ landForm })}
      />
      <Radio
        label="Climate"
        options={CLIMATE_OPTIONS}
        value={tile.climate}
        onChange={(climate) => update({ climate })}
      />
      <Radio
        label="Forest"
        options={BOOL_OPTIONS}
        value={tile.forest}
        onChange={(forest) => update({ forest })}
      />
      <Radio
        label="Wetlands"
        options={BOOL_OPTIONS}
        value={tile.wetlands}
        onChange={(wetlands) => update({ wetlands })}
      />
    </node>
  );
}

const panelStyle: BevyStyle = {
  flexDirection: "column",
  gap: 10,
};

const coordsStyle: BevyStyle = {
  color: "#cdd6f4",
  fontSize: 13,
  fontWeight: "bold",
};

const hintStyle: BevyStyle = {
  color: "#a6adc8",
  fontSize: 12,
};
