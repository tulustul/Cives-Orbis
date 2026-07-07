// Top-right "Editor" toggle. The editor is opt-in: off (the default) is game
// mode where map clicks select units; on shows the editor panel and hands map
// clicks to it. Bevy mirrors the flag via editor.setEnabled.

import { useState } from "react";
import { BevyStyle } from "bevy-react/jsx";
import { bevy } from "../bevy";
import { Editor } from "./Editor";

export function EditorToggle() {
  const [enabled, setEnabled] = useState(false);

  const toggle = () => {
    const next = !enabled;
    setEnabled(next);
    bevy.editor.setEnabled({ enabled: next });
  };

  return (
    <>
      {/* The no-op onPointerDown claims PointerCapture, so clicks on the
          panel or button never reach the map underneath. */}
      {enabled && (
        <node style={panelStyle} onPointerDown={() => {}}>
          <Editor />
        </node>
      )}
      <node style={toggleStyle} onPointerDown={() => {}}>
        <button
          style={enabled ? activeButtonStyle : buttonStyle}
          hoverStyle={buttonHoverStyle}
          onClick={toggle}
        >
          <text style={labelStyle}>Editor</text>
        </button>
      </node>
    </>
  );
}

const panelStyle: BevyStyle = {
  flexDirection: "column",
  margin: 12,
  padding: 14,
  borderRadius: 8,
  backgroundColor: "#1e1e2ef2",
  width: 280,
};

const toggleStyle: BevyStyle = {
  positionType: "absolute",
  top: 12,
  right: 12,
};

const buttonStyle: BevyStyle = {
  padding: { top: 6, bottom: 6, left: 14, right: 14 },
  borderRadius: 6,
  backgroundColor: "#1e1e2ef2",
};

const activeButtonStyle: BevyStyle = {
  ...buttonStyle,
  backgroundColor: "#5a7fd6",
};

const buttonHoverStyle: BevyStyle = {
  backgroundColor: "#89b4fa",
};

const labelStyle: BevyStyle = {
  color: "#cdd6f4",
  fontSize: 13,
};
