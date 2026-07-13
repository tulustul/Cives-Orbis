// Full-screen main menu overlay, mirroring the TS GameMenu/MainMenu: a title
// logo (cold start only) above a large ornate box whose entries are centered
// bold text with hover flanking-lines. Shown at cold start and toggled with
// ESC while a game runs.

import { useState } from "react";
import { BevyStyle } from "bevy-react/jsx";
import { bevy } from "../bevy";
import { OrnateBox } from "../components/OrnateBox";
import { Colors, FontSizes, Shadows } from "../theme";
import { useMenuStore } from "../store/menuStore";
import { NewGameMenu } from "./NewGameMenu";

// title.png is 803x756.
const LOGO_WIDTH = 360;
const LOGO_ASPECT = 803 / 756;

export function MainMenu() {
  const view = useMenuStore((state) => state.view);
  const gameRunning = useMenuStore((state) => state.gameRunning);

  return (
    // The no-op onPointerDown claims pointer capture, so clicks on the
    // overlay never paint or pan the map underneath.
    <node style={overlayStyle} onPointerDown={() => {}}>
      {!gameRunning && (
        <image
          src="ui/title.png"
          style={{ width: LOGO_WIDTH, height: LOGO_WIDTH / LOGO_ASPECT }}
        />
      )}
      <OrnateBox
        variant="regular"
        style={panelStyle}
        contentStyle={contentStyle}
      >
        {view === "main" ? <MainView /> : <NewGameMenu />}
      </OrnateBox>
    </node>
  );
}

function MainView() {
  const gameRunning = useMenuStore((state) => state.gameRunning);
  const setView = useMenuStore((state) => state.setView);
  const hide = useMenuStore((state) => state.hide);

  return (
    <node style={itemsStyle}>
      <MenuItem label="New" onClick={() => setView("newGame")} />
      {gameRunning && <MenuItem label="Return" onClick={hide} />}
      <MenuItem label="Quit" onClick={() => bevy.game.quit({})} />
    </node>
  );
}

function MenuItem({ label, onClick }: { label: string; onClick: () => void }) {
  const [hover, setHover] = useState(false);
  return (
    <button
      style={itemStyle}
      onClick={onClick}
      onPointerEnter={() => setHover(true)}
      onPointerLeave={() => setHover(false)}
    >
      {hover && <node style={lineStyle} />}
      <text style={itemTextStyle}>{label}</text>
      {hover && <node style={lineStyle} />}
    </button>
  );
}

const overlayStyle: BevyStyle = {
  positionType: "absolute",
  left: 0,
  top: 0,
  width: "100%",
  height: "100%",
  flexDirection: "column",
  alignItems: "center",
  justifyContent: "center",
  gap: 24,
  backgroundColor: Colors.scrim,
};

const panelStyle: BevyStyle = {
  width: 480,
};

const contentStyle: BevyStyle = {
  width: "100%",
  padding: { top: 28, bottom: 28, left: 56, right: 56 },
};

const itemsStyle: BevyStyle = {
  width: "100%",
  flexDirection: "column",
  alignItems: "stretch",
  gap: 4,
};

const itemStyle: BevyStyle = {
  width: "100%",
  flexDirection: "row",
  alignItems: "center",
  justifyContent: "center",
  gap: 12,
  padding: { top: 10, bottom: 10, left: 16, right: 16 },
  cursor: "pointer",
};

const lineStyle: BevyStyle = {
  flexGrow: 1,
  height: 3,
  alignSelf: "center",
  backgroundColor: Colors.textDark,
};

const itemTextStyle: BevyStyle = {
  color: Colors.textDark,
  fontSize: FontSizes.xl,
  fontWeight: "bold",
  textShadow: Shadows.text,
};
