// The persistent top-right bar: current turn number plus the "Editor"
// toggle. The editor is opt-in — off (the default) is game mode; toggling on
// shows the editor panel and hands map clicks to it (editor.setEnabled).

import { useEffect, useState } from "react";
import { BevyStyle } from "bevy-react/jsx";
import { bevy } from "../bevy";
import { Editor } from "../editor/Editor";

export function TopBar() {
  const [turn, setTurn] = useState(1);
  const [editorEnabled, setEditorEnabled] = useState(false);

  useEffect(() => {
    let mounted = true;
    bevy.game.getState().then(({ turn }) => {
      if (mounted && turn != null) setTurn(turn);
    });
    const off = bevy.on("game.turnChanged", ({ turn }) => setTurn(turn));
    return () => {
      mounted = false;
      off();
    };
  }, []);

  const toggleEditor = () => {
    const next = !editorEnabled;
    setEditorEnabled(next);
    bevy.editor.setEnabled({ enabled: next });
  };

  return (
    <>
      {/* The no-op onPointerDown claims PointerCapture, so clicks on the
          bar or panel never reach the map underneath. */}
      {editorEnabled && (
        <node style={panelStyle} onPointerDown={() => {}}>
          <Editor />
        </node>
      )}
      <node style={barStyle} onPointerDown={() => {}}>
        <text style={turnStyle}>Turn {turn}</text>
        <button
          style={editorEnabled ? activeButtonStyle : buttonStyle}
          hoverStyle={buttonHoverStyle}
          onClick={toggleEditor}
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

const barStyle: BevyStyle = {
  positionType: "absolute",
  top: 12,
  right: 12,
  flexDirection: "row",
  alignItems: "center",
  gap: 12,
  padding: { top: 6, bottom: 6, left: 14, right: 14 },
  borderRadius: 8,
  backgroundColor: "#1e1e2ef2",
};

const turnStyle: BevyStyle = {
  color: "#cdd6f4",
  fontSize: 14,
  fontWeight: "bold",
};

const buttonStyle: BevyStyle = {
  padding: { top: 4, bottom: 4, left: 10, right: 10 },
  borderRadius: 6,
  backgroundColor: "#313244",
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
