// Editor UI state that must outlive the Editor panel (it unmounts whenever
// the editor is toggled off, so panel-local state would desync from the Bevy
// resources it mirrors). Also owns the editor on/off flag, so the top-bar
// toggle, the bottom-bar mount, and the minimap-hide all read one source.

import { create } from "zustand";
import { bevy } from "../bevy";

interface EditorUiState {
  /** Whether the editor is open (bottom bar shown, map clicks go to it). */
  editorEnabled: boolean;
  setEditorEnabled(enabled: boolean): void;
  /** Mirrors Bevy's render-only FogOfWarEnabled resource. */
  fogEnabled: boolean;
  toggleFog(): void;
  /** New game: Bevy resets its per-game resources; mirror them. */
  reset(): void;
}

export const useEditorStore = create<EditorUiState>((set) => ({
  editorEnabled: false,
  setEditorEnabled: (editorEnabled) => {
    bevy.editor.setEnabled({ enabled: editorEnabled });
    set({ editorEnabled });
  },
  fogEnabled: true,
  toggleFog: () =>
    set((state) => {
      const fogEnabled = !state.fogEnabled;
      bevy.editor.setFogOfWar({ enabled: fogEnabled });
      return { fogEnabled };
    }),
  reset: () => set({ fogEnabled: true, editorEnabled: false }),
}));
