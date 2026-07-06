// Menu/UI state. Screen state lives entirely in React; Bevy only reports
// whether a game exists (`game.stateChanged` / `game.getState`).

import { create } from "zustand";

type MenuView = "main" | "newGame";

interface MenuState {
  open: boolean;
  view: MenuView;
  gameRunning: boolean;
  show(): void;
  hide(): void;
  setView(view: MenuView): void;
  /** ESC. No-op while the menu is open with no game behind it. */
  toggle(): void;
  /** Fed by Bevy's game.stateChanged; running also hides the menu. */
  setGameRunning(running: boolean): void;
}

export const useMenuStore = create<MenuState>((set) => ({
  open: true,
  view: "main",
  gameRunning: false,
  show: () => set({ open: true, view: "main" }),
  hide: () => set({ open: false }),
  setView: (view) => set({ view }),
  toggle: () =>
    set((state) => {
      if (state.open) {
        return state.gameRunning ? { open: false } : state;
      }
      return { open: true, view: "main" as const };
    }),
  setGameRunning: (running) =>
    set((state) => {
      if (state.gameRunning === running) {
        return state;
      }
      return running
        ? { gameRunning: true, open: false }
        : { gameRunning: false, open: true, view: "main" as const };
    }),
}));
