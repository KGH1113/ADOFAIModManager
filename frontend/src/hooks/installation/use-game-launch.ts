import type { AppApi } from "@/api/app-api";
import { useManager } from "@/app/manager-provider";
import { needsLaunchOption } from "@/models/installation/launch-option";
import { useGameLaunchStore } from "@/state/installation/game-launch-store";
import { useUmmUpdateStore } from "@/state/installation/umm-update-store";

/** How long the game gets to show up after Steam was asked to start it. */
export const LAUNCH_TIMEOUT_MS = 60_000;

export type GameLaunchStatus = "ready" | "steam" | "starting" | "running" | "busy" | "noOption";

/**
 * The sidebar's "Launch game" button. It always goes through Steam, so Steam applies the launch
 * option UnityDoorstop needs on macOS and Linux, and it is hidden without UMM or Steam.
 */
export function useGameLaunch() {
  const { game, locked } = useManager();
  const state = useGameLaunchStore();
  const updating = useUmmUpdateStore((store) => store.phase === "updating");
  const set = useGameLaunchStore.setState;
  const installation = game.data;
  const launch = installation?.launch;
  const visible = !!installation?.installed && !!launch?.steamFound;
  // An old assembly patch still starts UMM on its own, whatever Steam's launch option says.
  const withoutMods =
    needsLaunchOption(launch) &&
    installation?.injection !== "assembly" &&
    installation?.injection !== "both";
  const status: GameLaunchStatus = installation?.gameRunning
    ? "running"
    : state.launching
      ? state.launching.steam
        ? "starting"
        : "steam"
      : updating || locked
        ? "busy"
        : withoutMods
          ? "noOption"
          : "ready";

  /** Asks Steam to start the game; the running check takes it from there. */
  const startLaunch = async (api: AppApi) => {
    const steam = await api.installation.isSteamRunning().catch(() => true);
    set({ launching: { steam, at: Date.now() }, failed: false });
    try {
      await api.desktop.openSystemLink("steam_run");
    } catch {
      set({ launching: null, failed: true });
    }
  };

  return {
    ...state,
    visible,
    status,
    startLaunch,
    press: (api: AppApi) => {
      if (status === "noOption") return set({ noOptionOpen: true });
      if (status === "ready") return startLaunch(api);
    },
    closeNoOption: () => set({ noOptionOpen: false }),
    dismissFailure: () => set({ failed: false }),
  };
}
