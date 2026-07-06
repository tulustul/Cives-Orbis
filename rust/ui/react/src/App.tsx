import { BevyStyle } from "bevy-react/jsx";
import { Editor } from "./editor/Editor";
import { Minimap } from "./minimap/Minimap";

export function App() {
  return (
    <node style={screenStyle}>
      {/* The no-op onPointerDown gives the panel an Interaction, so hovering
          or clicking it sets PointerCapture.over_ui and the map underneath
          doesn't paint or pan. */}
      <node style={panelStyle} onPointerDown={() => {}}>
        <Editor />
      </node>
      <Minimap />
    </node>
  );
}

const screenStyle: BevyStyle = {
  width: "100%",
  height: "100%",
  flexDirection: "row",
  alignItems: "flexStart",
};

const panelStyle: BevyStyle = {
  flexDirection: "column",
  margin: 12,
  padding: 14,
  borderRadius: 8,
  backgroundColor: "#1e1e2ef2",
  width: 280,
};
