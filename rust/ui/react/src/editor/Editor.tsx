// The map editor panel: Tile / Tiles painter / Borders tabs. The active tab
// doubles as the Bevy-side editor mode (select vs paint vs borders).

import { useState } from "react";
import { BevyStyle } from "bevy-react/jsx";
import { bevy, EditorMode } from "../bevy";
import { useEditorStore } from "../store/editorStore";
import { BordersPainter } from "./BordersPainter";
import { TileEditor } from "./TileEditor";
import { TilesPainter } from "./TilesPainter";

const TABS: { mode: EditorMode; label: string }[] = [
  { mode: "Tile", label: "Tile" },
  { mode: "Paint", label: "Tiles painter" },
  { mode: "Borders", label: "Borders" },
];

export function Editor() {
  const [tab, setTab] = useState<EditorMode>("Tile");
  const fogEnabled = useEditorStore((state) => state.fogEnabled);
  const toggleFog = useEditorStore((state) => state.toggleFog);

  const selectTab = (mode: EditorMode) => {
    setTab(mode);
    bevy.editor.setMode({ mode });
  };

  return (
    <node style={editorStyle}>
      <text style={titleStyle}>Map editor</text>
      <node style={tabsStyle}>
        {TABS.map(({ mode, label }) => (
          <button
            key={mode}
            style={mode === tab ? activeTabStyle : tabStyle}
            hoverStyle={tabHoverStyle}
            onClick={() => selectTab(mode)}
          >
            <text style={tabTextStyle}>{label}</text>
          </button>
        ))}
      </node>
      {tab === "Tile" ? (
        <TileEditor />
      ) : tab === "Paint" ? (
        <TilesPainter />
      ) : (
        <BordersPainter />
      )}
      <node style={fogRowStyle}>
        <button
          style={fogEnabled ? activeTabStyle : tabStyle}
          hoverStyle={tabHoverStyle}
          onClick={toggleFog}
        >
          <text style={tabTextStyle}>Fog of war</text>
        </button>
        <button
          style={tabStyle}
          hoverStyle={tabHoverStyle}
          onClick={() => bevy.editor.revealAll({})}
        >
          <text style={tabTextStyle}>Reveal all tiles</text>
        </button>
      </node>
    </node>
  );
}

const editorStyle: BevyStyle = {
  flexDirection: "column",
  gap: 12,
};

const titleStyle: BevyStyle = {
  color: "#cdd6f4",
  fontSize: 16,
  fontWeight: "bold",
};

const tabsStyle: BevyStyle = {
  flexDirection: "row",
  gap: 4,
};

const fogRowStyle: BevyStyle = {
  flexDirection: "row",
  gap: 4,
};

const tabStyle: BevyStyle = {
  padding: { top: 4, bottom: 4, left: 10, right: 10 },
  borderRadius: 4,
  backgroundColor: "#313244",
};

const activeTabStyle: BevyStyle = {
  ...tabStyle,
  backgroundColor: "#5a7fd6",
};

const tabHoverStyle: BevyStyle = {
  backgroundColor: "#89b4fa",
};

const tabTextStyle: BevyStyle = {
  color: "#cdd6f4",
  fontSize: 13,
};
