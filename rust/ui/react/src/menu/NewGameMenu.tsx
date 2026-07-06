// New-game screen: map size and sea level presets. Start hands the options to
// Bevy; the menu hides itself when game.stateChanged reports the new game.

import { useState } from "react";
import { BevyStyle } from "bevy-react/jsx";
import { bevy } from "../bevy";
import { Radio } from "../components/Radio";
import { useMenuStore } from "../store/menuStore";
import {
  DEFAULT_MAP_SIZE,
  DEFAULT_SEA_LEVEL,
  MAP_SIZE_OPTIONS,
  MapSize,
  SEA_LEVEL_OPTIONS,
} from "./constants";

export function NewGameMenu() {
  const setView = useMenuStore((state) => state.setView);
  const [mapSize, setMapSize] = useState<MapSize>(DEFAULT_MAP_SIZE);
  const [seaLevel, setSeaLevel] = useState(DEFAULT_SEA_LEVEL);

  const start = () => {
    bevy.game.new({
      width: mapSize.width,
      height: mapSize.height,
      seaLevel,
    });
  };

  return (
    <node style={panelStyle}>
      <text style={titleStyle}>New game</text>
      <Radio
        label="Map size"
        options={MAP_SIZE_OPTIONS}
        value={mapSize}
        onChange={setMapSize}
      />
      <Radio
        label="Sea level"
        options={SEA_LEVEL_OPTIONS}
        value={seaLevel}
        onChange={setSeaLevel}
      />
      <node style={actionsStyle}>
        <button style={startStyle} hoverStyle={hoverStyle} onClick={start}>
          <text style={buttonTextStyle}>Start</text>
        </button>
        <button
          style={backStyle}
          hoverStyle={hoverStyle}
          onClick={() => setView("main")}
        >
          <text style={buttonTextStyle}>Back</text>
        </button>
      </node>
    </node>
  );
}

const panelStyle: BevyStyle = {
  flexDirection: "column",
  gap: 12,
};

const titleStyle: BevyStyle = {
  color: "#cdd6f4",
  fontSize: 16,
  fontWeight: "bold",
};

const actionsStyle: BevyStyle = {
  flexDirection: "row",
  gap: 8,
  margin: { top: 4 },
};

const startStyle: BevyStyle = {
  padding: { top: 6, bottom: 6, left: 16, right: 16 },
  borderRadius: 4,
  backgroundColor: "#5a7fd6",
};

const backStyle: BevyStyle = {
  padding: { top: 6, bottom: 6, left: 16, right: 16 },
  borderRadius: 4,
  backgroundColor: "#45475a",
};

const hoverStyle: BevyStyle = {
  backgroundColor: "#89b4fa",
};

const buttonTextStyle: BevyStyle = {
  color: "#cdd6f4",
  fontSize: 13,
};
