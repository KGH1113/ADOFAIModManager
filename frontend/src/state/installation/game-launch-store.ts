import { create } from "zustand";
import type { AppApi } from "@/api/app-api";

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

/**
 * Asks Steam to start the game and tracks it until the running check sees it, for the sidebar
 * button and for "add the launch option and launch".
 */
export async function startGameLaunch(api: AppApi, steamWasRunning?: boolean) {
  const steam = steamWasRunning ?? (await api.installation.isSteamRunning().catch(() => true));
  useGameLaunchStore.setState({ launching: { steam, at: Date.now() }, failed: false });
  try {
    await api.desktop.openSystemLink("steam_run");
    return true;
  } catch {
    useGameLaunchStore.setState({ launching: null, failed: true });
    return false;
  }
}
