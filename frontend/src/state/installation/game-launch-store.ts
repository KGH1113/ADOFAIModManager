import { create } from "zustand";

interface GameLaunchState {
  /**
   * Set from pressing "Launch game" until the running check sees ADOFAI or the wait ends.
   * `steam` is whether Steam was already running, which decides the line under the button.
   */
  launching: { steam: boolean; at: number } | null;
  /** The game did not start in time; a toast offers to try again. */
  failed: boolean;
  noOptionOpen: boolean;
}

export const initialGameLaunchState: GameLaunchState = {
  launching: null,
  failed: false,
  noOptionOpen: false,
};

export const useGameLaunchStore = create<GameLaunchState>(() => initialGameLaunchState);
