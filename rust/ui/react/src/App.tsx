import { useEffect } from "react";
import { BevyStyle } from "bevy-react/jsx";
import { bevy } from "./bevy";
import { EditorToggle } from "./editor/EditorToggle";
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
      {/* Remounting on every new game resets the editor toggle to game mode
          (matching the reset Bevy EditorState) and re-fetches the minimap
          aspect for the new map. */}
      {gameRunning && (
        <>
          <EditorToggle />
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
