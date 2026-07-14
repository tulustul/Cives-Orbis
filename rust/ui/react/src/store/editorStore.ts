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
  /** Mirrors Bevy's render-only GridVisible resource (tile-edge grid). */
  gridVisible: boolean;
  toggleGrid(): void;
  /** Mirrors Bevy's WireframeEnabled resource (global wireframe + no flatten). */
  wireframeEnabled: boolean;
  toggleWireframe(): void;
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
  gridVisible: true,
  toggleGrid: () =>
    set((state) => {
      const gridVisible = !state.gridVisible;
      bevy.editor.setGridVisible({ visible: gridVisible });
      return { gridVisible };
    }),
  wireframeEnabled: false,
  toggleWireframe: () =>
    set((state) => {
      const wireframeEnabled = !state.wireframeEnabled;
      bevy.editor.setWireframe({ enabled: wireframeEnabled });
      return { wireframeEnabled };
    }),
  reset: () =>
    set({
      fogEnabled: true,
      gridVisible: true,
      wireframeEnabled: false,
      editorEnabled: false,
    }),
}));
