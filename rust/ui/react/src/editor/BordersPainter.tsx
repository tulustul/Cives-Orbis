// Borders painter tab: pick a player (or erase) and a brush size; Bevy
// paints tile ownership. The roster is fetched once per mount — players are
// static for the lifetime of a game and the editor remounts per game.

import { useEffect, useState } from "react";
import { BevyStyle } from "bevy-react/jsx";
import { bevy, EditorPlayerInfo } from "../bevy";
import { Radio } from "../components/Radio";
import { SIZE_OPTIONS } from "./constants";

export function BordersPainter() {
  const [players, setPlayers] = useState<EditorPlayerInfo[]>([]);
  const [player, setPlayer] = useState<number | null>(null);
  const [size, setSize] = useState(1);

  useEffect(() => {
    bevy.editor.getPlayers().then((roster) => setPlayers(roster.players));
  }, []);

  useEffect(() => {
    bevy.editor.setBordersBrush({ size, player });
  }, [size, player]);

  return (
    <node style={panelStyle}>
      <Radio
        label="Brush size"
        options={SIZE_OPTIONS}
        value={size}
        onChange={setSize}
      />
      <node style={groupStyle}>
        <text style={labelStyle}>Player</text>
        <node style={playersStyle}>
          {players.map((entry) => (
            <button
              key={entry.id}
              style={entry.id === player ? selectedStyle : optionStyle}
              hoverStyle={hoverStyle}
              onClick={() => setPlayer(entry.id)}
            >
              <node
                style={{
                  ...swatchStyle,
                  backgroundColor: entry.primary,
                  borderColor: entry.secondary,
                }}
              />
              <text style={optionTextStyle}>{entry.name}</text>
            </button>
          ))}
          <button
            style={player === null ? selectedStyle : optionStyle}
            hoverStyle={hoverStyle}
            onClick={() => setPlayer(null)}
          >
            <text style={optionTextStyle}>Erase</text>
          </button>
        </node>
      </node>
    </node>
  );
}

const panelStyle: BevyStyle = {
  flexDirection: "column",
  gap: 10,
};

const groupStyle: BevyStyle = {
  flexDirection: "column",
  gap: 4,
};

const labelStyle: BevyStyle = {
  color: "#a6adc8",
  fontSize: 12,
  fontWeight: "bold",
};

const playersStyle: BevyStyle = {
  flexDirection: "row",
  flexWrap: "wrap",
  gap: 4,
};

const optionStyle: BevyStyle = {
  flexDirection: "row",
  alignItems: "center",
  gap: 6,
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

const swatchStyle: BevyStyle = {
  width: 14,
  height: 14,
  border: 2,
  borderRadius: 3,
};

const optionTextStyle: BevyStyle = {
  color: "#cdd6f4",
  fontSize: 12,
};
