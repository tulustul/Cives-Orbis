// The map editor: a full-width bottom bar (like the TS EditorMode) wrapped in
// the ornate frame. Tabs sit top-left; the fog/reveal/close options cluster is
// pinned top-right. The active tab doubles as the Bevy-side editor mode
// (select vs paint vs borders).

import { useState } from "react";
import { BevyStyle } from "bevy-react/jsx";
import { bevy, EditorMode } from "../bevy";
import { Button } from "../components/Button";
import { OrnateBox } from "../components/OrnateBox";
import { Toggle } from "../components/Toggle";
import { Colors, FontSizes } from "../theme";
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
  const gridVisible = useEditorStore((state) => state.gridVisible);
  const toggleGrid = useEditorStore((state) => state.toggleGrid);
  const wireframeEnabled = useEditorStore((state) => state.wireframeEnabled);
  const toggleWireframe = useEditorStore((state) => state.toggleWireframe);
  const setEditorEnabled = useEditorStore((state) => state.setEditorEnabled);

  const selectTab = (mode: EditorMode) => {
    setTab(mode);
    bevy.editor.setMode({ mode });
  };

  return (
    // The no-op onPointerDown claims PointerCapture, so clicks on the bar
    // never paint or pan the map underneath.
    <OrnateBox style={barStyle} contentStyle={contentStyle}>
      <node style={tabsStyle} onPointerDown={() => {}}>
        {TABS.map(({ mode, label }) => (
          <button
            key={mode}
            style={mode === tab ? activeTabStyle : tabStyle}
            hoverStyle={mode === tab ? undefined : tabHoverStyle}
            onClick={() => selectTab(mode)}
          >
            <text style={tabTextStyle}>{label}</text>
          </button>
        ))}
      </node>

      <node style={bodyStyle} onPointerDown={() => {}}>
        {tab === "Tile" ? (
          <TileEditor />
        ) : tab === "Paint" ? (
          <TilesPainter />
        ) : (
          <BordersPainter />
        )}
      </node>

      <node style={optionsStyle} onPointerDown={() => {}}>
        <Toggle label="Fog of war" checked={fogEnabled} onChange={toggleFog} />
        <Toggle label="Grid" checked={gridVisible} onChange={toggleGrid} />
        <Toggle
          label="Wireframe"
          checked={wireframeEnabled}
          onChange={toggleWireframe}
        />
        <Button label="Reveal map" onClick={() => bevy.editor.revealAll({})} />
        <Button label="Close" onClick={() => setEditorEnabled(false)} />
      </node>
    </OrnateBox>
  );
}

const barStyle: BevyStyle = {
  positionType: "absolute",
  left: 0,
  right: 0,
  bottom: 0,
  height: 300,
};

const contentStyle: BevyStyle = {
  width: "100%",
  height: "100%",
  padding: { top: 10, bottom: 10, left: 16, right: 16 },
  gap: 12,
};

const tabsStyle: BevyStyle = {
  flexDirection: "row",
  gap: 16,
};

const tabStyle: BevyStyle = {
  padding: { top: 4, bottom: 4, left: 12, right: 12 },
  border: { bottom: 3 },
  borderColor: Colors.amber200,
};

const activeTabStyle: BevyStyle = {
  ...tabStyle,
  borderColor: Colors.amber600,
};

const tabHoverStyle: BevyStyle = {
  borderColor: Colors.amber400,
};

const tabTextStyle: BevyStyle = {
  color: Colors.textDark,
  fontSize: FontSizes.md,
  fontWeight: "semibold",
};

const bodyStyle: BevyStyle = {
  flexDirection: "row",
  alignItems: "flexStart",
  gap: 12,
  flexGrow: 1,
};

const optionsStyle: BevyStyle = {
  positionType: "absolute",
  top: 10,
  right: 16,
  flexDirection: "row",
  alignItems: "center",
  gap: 12,
};
