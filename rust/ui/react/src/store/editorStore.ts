// Editor UI state that must outlive the Editor panel (it unmounts whenever
// the top-bar editor toggle is off, so panel-local state would desync from
// the Bevy resources it mirrors).

import { create } from "zustand";
import { bevy } from "../bevy";

interface EditorUiState {
  /** Mirrors Bevy's render-only FogOfWarEnabled resource. */
  fogEnabled: boolean;
  toggleFog(): void;
  /** New game: Bevy resets FogOfWarEnabled to on; mirror it (no command). */
  reset(): void;
}

export const useEditorStore = create<EditorUiState>((set) => ({
  fogEnabled: true,
  toggleFog: () =>
    set((state) => {
      const fogEnabled = !state.fogEnabled;
      bevy.editor.setFogOfWar({ enabled: fogEnabled });
      return { fogEnabled };
    }),
  reset: () => set({ fogEnabled: true }),
}));
