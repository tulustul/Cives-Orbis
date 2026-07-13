import { useEffect } from "react";
import { BevyStyle } from "bevy-react/jsx";
import { bevy } from "./bevy";
import { Editor } from "./editor/Editor";
import { TopBar } from "./game/TopBar";
import { TurnToast } from "./game/TurnToast";
import { MainMenu } from "./menu/MainMenu";
import { Minimap } from "./minimap/Minimap";
import { useEditorStore } from "./store/editorStore";
import { useMenuStore } from "./store/menuStore";

export function App() {
  const open = useMenuStore((state) => state.open);
  const gameRunning = useMenuStore((state) => state.gameRunning);
  const editorEnabled = useEditorStore((state) => state.editorEnabled);

  useEffect(() => {
    const { setGameRunning, toggle } = useMenuStore.getState();
    // Subscribe before the getState fetch, so an autostarted game's event
    // can't slip between them.
    const offState = bevy.on("game.stateChanged", ({ running }) => {
      setGameRunning(running);
      // Bevy resets its per-game resources (fog toggle) on game creation.
      if (running) {
        useEditorStore.getState().reset();
      }
    });
    const offKey = bevy.on("keyDown", (event) => {
      if (event.key === "Escape" && !event.repeat) {
        toggle();
      }
      // Enter/Tab end the turn (TS map-context keybinding), but not while
      // the menu is open.
      if ((event.key === "Enter" || event.key === "Tab") && !event.repeat) {
        const { open, gameRunning } = useMenuStore.getState();
        if (gameRunning && !open) {
          bevy.game.nextTurn({});
        }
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
          <TopBar />
          <TurnToast />
          {editorEnabled ? <Editor /> : <Minimap />}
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
