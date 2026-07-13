// The persistent top-right bar: current turn number plus the "Editor" toggle.
// The editor is opt-in — off (the default) is game mode; toggling on shows the
// editor bottom bar and hands map clicks to it. The editor open-state and its
// mount both live outside this component (editorStore / App); the bar only
// flips the flag.

import { useEffect, useState } from "react";
import { BevyStyle } from "bevy-react/jsx";
import { bevy } from "../bevy";
import { Button } from "../components/Button";
import { OrnateBox } from "../components/OrnateBox";
import { Colors, FontSizes } from "../theme";
import { useEditorStore } from "../store/editorStore";

export function TopBar() {
  const [turn, setTurn] = useState(1);
  const editorEnabled = useEditorStore((state) => state.editorEnabled);
  const setEditorEnabled = useEditorStore((state) => state.setEditorEnabled);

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

  return (
    // The no-op onPointerDown claims PointerCapture, so clicks on the bar
    // never reach the map underneath.
    <OrnateBox style={barStyle} contentStyle={contentStyle}>
      <node style={rowStyle} onPointerDown={() => {}}>
        <text style={turnStyle}>Turn {turn}</text>
        <Button
          label="Editor"
          onClick={() => setEditorEnabled(!editorEnabled)}
        />
      </node>
    </OrnateBox>
  );
}

const barStyle: BevyStyle = {
  positionType: "absolute",
  top: 12,
  right: 12,
};

const contentStyle: BevyStyle = {
  padding: { top: 8, bottom: 8, left: 12, right: 12 },
};

const rowStyle: BevyStyle = {
  flexDirection: "row",
  alignItems: "center",
  gap: 12,
};

const turnStyle: BevyStyle = {
  color: Colors.textDark,
  fontSize: FontSizes.md,
  fontWeight: "bold",
};
