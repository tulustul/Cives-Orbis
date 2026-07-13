// Borders painter tab: pick a player (or erase) and a brush size; Bevy
// paints tile ownership. The roster is fetched once per mount — players are
// static for the lifetime of a game and the editor remounts per game.

import { useEffect, useState } from "react";
import { BevyStyle } from "bevy-react/jsx";
import { bevy, EditorPlayerInfo } from "../bevy";
import { Radio } from "../components/Radio";
import { Colors, FontSizes, Scrollbar } from "../theme";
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
    <node style={palettesStyle}>
      <Radio
        label="Brush size"
        options={SIZE_OPTIONS}
        value={size}
        onChange={setSize}
      />
      <node style={cardStyle}>
        <text style={labelStyle}>Player</text>
        <node style={optionsStyle}>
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

const palettesStyle: BevyStyle = {
  flexDirection: "row",
  alignItems: "flexStart",
  gap: 12,
};

const cardStyle: BevyStyle = {
  flexDirection: "column",
  minWidth: 140,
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
  flexDirection: "row",
  alignItems: "center",
  gap: 6,
  padding: { top: 4, bottom: 4, left: 8, right: 8 },
};

const selectedStyle: BevyStyle = {
  ...optionStyle,
  backgroundColor: Colors.successSelected,
};

const hoverStyle: BevyStyle = {
  backgroundColor: Colors.successHover,
};

const swatchStyle: BevyStyle = {
  width: 14,
  height: 14,
  border: 2,
  borderRadius: 7,
};

const optionTextStyle: BevyStyle = {
  color: Colors.textDark,
  fontSize: FontSizes.xs,
  fontWeight: "semibold",
};
