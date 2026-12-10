import type { AppApi } from "@/api/app-api";
import { useManager } from "@/app/manager-provider";
import { startGameLaunch, useGameLaunchStore } from "@/state/installation/game-launch-store";
import { useUmmUpdateStore } from "@/state/installation/umm-update-store";

/** How long the game gets to show up after Steam was asked to start it. */
export const LAUNCH_TIMEOUT_MS = 60_000;

/** "busy" is the UMM update; "locked" is any other work or a dialog that holds the app. */
export type GameLaunchStatus =
  | "ready"
  | "steam"
  | "starting"
  | "running"
  | "busy"
  | "locked"
  | "noOption";

/**
 * The sidebar's "Launch game" button. It always goes through Steam, so Steam applies the launch
 * option UnityDoorstop needs on macOS and Linux, and it is hidden without UMM or Steam.
 */
export function useGameLaunch() {
  const { game, locked } = useManager();
  const state = useGameLaunchStore();
  const updating = useUmmUpdateStore(
    (store) => store.phase === "updating" && store.kind === "update",
  );
  const set = useGameLaunchStore.setState;
  const installation = game.data;
  const launch = installation?.launch;
  const visible = !!installation?.installed && !!launch?.steamFound;
  // An old assembly patch still starts UMM on its own, whatever Steam's launch option says.
  const patched = installation?.injection === "assembly" || installation?.injection === "both";
  const withoutMods = !!launch?.required && launch.state === "missing" && !patched;
  // AMM could not read the option (several Steam accounts, for one): it may be missing, so the
  // button asks first too, in its own words.
  const unverified = !!launch?.required && launch.state === "unknown" && !patched;
  const status: GameLaunchStatus = installation?.gameRunning
    ? "running"
    : state.launching
      ? state.launching.steam
        ? "starting"
        : "steam"
      : updating
        ? "busy"
        : locked
          ? "locked"
          : withoutMods || unverified
            ? "noOption"
            : "ready";

  /** Asks Steam to start the game; the running check takes it from there. */
  const startLaunch = (api: AppApi) => startGameLaunch(api, installation?.gamePath ?? null);

  return {
    ...state,
    visible,
    status,
    unverified,
    startLaunch,
    press: (api: AppApi) => {
      if (status === "noOption") return set({ noOptionOpen: true });
      if (status === "ready") return startLaunch(api);
    },
    closeNoOption: () => set({ noOptionOpen: false }),
    dismissFailure: () => set({ failed: false }),
  };
}
