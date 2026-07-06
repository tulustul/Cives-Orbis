// Full-screen main menu overlay: New game / Return / Quit. Shown at cold
// start and toggled with ESC while a game runs.

import { BevyStyle } from "bevy-react/jsx";
import { bevy } from "../bevy";
import { useMenuStore } from "../store/menuStore";
import { NewGameMenu } from "./NewGameMenu";

export function MainMenu() {
  const view = useMenuStore((state) => state.view);

  return (
    // The no-op onPointerDown claims pointer capture, so clicks on the
    // overlay never paint or pan the map underneath.
    <node style={overlayStyle} onPointerDown={() => {}}>
      <node style={panelStyle}>
        {view === "main" ? <MainView /> : <NewGameMenu />}
      </node>
    </node>
  );
}

function MainView() {
  const gameRunning = useMenuStore((state) => state.gameRunning);
  const setView = useMenuStore((state) => state.setView);
  const hide = useMenuStore((state) => state.hide);

  return (
    <node style={itemsStyle}>
      <text style={titleStyle}>Cives Orbis</text>
      <MenuButton label="New game" onClick={() => setView("newGame")} />
      {gameRunning && <MenuButton label="Return" onClick={hide} />}
      <MenuButton label="Quit" onClick={() => bevy.game.quit({})} />
    </node>
  );
}

function MenuButton({ label, onClick }: { label: string; onClick: () => void }) {
  return (
    <button style={buttonStyle} hoverStyle={buttonHoverStyle} onClick={onClick}>
      <text style={buttonTextStyle}>{label}</text>
    </button>
  );
}

const overlayStyle: BevyStyle = {
  positionType: "absolute",
  left: 0,
  top: 0,
  width: "100%",
  height: "100%",
  alignItems: "center",
  justifyContent: "center",
  backgroundColor: "#1e1e2ecc",
};

const panelStyle: BevyStyle = {
  flexDirection: "column",
  padding: 20,
  borderRadius: 8,
  backgroundColor: "#1e1e2ef2",
  width: 320,
};

const itemsStyle: BevyStyle = {
  flexDirection: "column",
  gap: 8,
};

const titleStyle: BevyStyle = {
  color: "#cdd6f4",
  fontSize: 22,
  fontWeight: "bold",
  margin: { bottom: 8 },
  alignSelf: "center",
};

const buttonStyle: BevyStyle = {
  padding: { top: 8, bottom: 8, left: 16, right: 16 },
  borderRadius: 4,
  backgroundColor: "#313244",
  justifyContent: "center",
};

const buttonHoverStyle: BevyStyle = {
  backgroundColor: "#89b4fa",
};

const buttonTextStyle: BevyStyle = {
  color: "#cdd6f4",
  fontSize: 14,
};
