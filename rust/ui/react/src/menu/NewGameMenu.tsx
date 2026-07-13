// New-game screen: map size and sea level presets. Start hands the options to
// Bevy; the menu hides itself when game.stateChanged reports the new game.
// Rendered inside MainMenu's OrnateBox, so this returns just the content.

import { useState } from "react";
import { BevyStyle } from "bevy-react/jsx";
import { bevy } from "../bevy";
import { Button } from "../components/Button";
import { Radio } from "../components/Radio";
import { Colors, Fonts, FontSizes, Shadows } from "../theme";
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
      <node style={palettesStyle}>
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
      </node>
      <node style={actionsStyle}>
        <Button label="Start" onClick={start} style={actionButtonStyle} />
        <Button
          label="Back"
          onClick={() => setView("main")}
          style={actionButtonStyle}
        />
      </node>
    </node>
  );
}

const panelStyle: BevyStyle = {
  width: "100%",
  flexDirection: "column",
  alignItems: "center",
  gap: 12,
};

const titleStyle: BevyStyle = {
  color: Colors.textDark,
  fontFamily: Fonts.serif,
  fontSize: FontSizes.xxl,
  fontWeight: "bold",
  letterSpacing: 2,
  textShadow: Shadows.text,
  alignSelf: "center",
};

const palettesStyle: BevyStyle = {
  flexDirection: "row",
  alignItems: "flexStart",
  justifyContent: "center",
  gap: 12,
};

const actionsStyle: BevyStyle = {
  flexDirection: "row",
  justifyContent: "center",
  gap: 8,
  margin: { top: 4 },
};

const actionButtonStyle: BevyStyle = {
  height: 30,
  flexGrow: 1,
};
