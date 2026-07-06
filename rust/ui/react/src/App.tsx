import { useEffect } from "react";
import { BevyStyle } from "bevy-react/jsx";
import { bevy } from "./bevy";
import { Editor } from "./editor/Editor";
import { MainMenu } from "./menu/MainMenu";
import { Minimap } from "./minimap/Minimap";
import { useMenuStore } from "./store/menuStore";

export function App() {
  const open = useMenuStore((state) => state.open);
  const gameRunning = useMenuStore((state) => state.gameRunning);

  useEffect(() => {
    const { setGameRunning, toggle } = useMenuStore.getState();
    // Subscribe before the getState fetch, so an autostarted game's event
    // can't slip between them.
    const offState = bevy.on("game.stateChanged", ({ running }) =>
      setGameRunning(running),
    );
    const offKey = bevy.on("keyDown", (event) => {
      if (event.key === "Escape" && !event.repeat) {
        toggle();
      }
    });
    bevy.game.getState().then(({ running }) => setGameRunning(running));
    return () => {
      offState();
      offKey();
    };
  }, []);

  return (
    <node style={screenStyle}>
      {/* Remounting on every new game resets the editor panel to defaults
          (matching the reset Bevy EditorState) and re-fetches the minimap
          aspect for the new map. */}
      {gameRunning && (
        <>
          {/* The no-op onPointerDown gives the panel an Interaction, so
              hovering or clicking it sets PointerCapture.over_ui and the map
              underneath doesn't paint or pan. */}
          <node style={panelStyle} onPointerDown={() => {}}>
            <Editor />
          </node>
          <Minimap />
        </>
      )}
      {open && <MainMenu />}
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
