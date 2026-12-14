import { useQueryClient } from "@tanstack/react-query";
import { useApi } from "@/api/app-api-provider";
import { useManager } from "@/app/manager-provider";
import { type Installation, keepLaunch } from "@/models/installation/installation-model";
import { toUmmFailure } from "@/models/installation/umm-update-failure";
import { installationKey, setGameRunning } from "@/state/installation/installation-queries";
import { useAppModsStore } from "@/state/mods/app-mods-store";
import { useOperations } from "@/state/operations/operations-store";
import { usePreferences } from "@/state/preferences/preferences-store";

/**
 * Moves the mods that UMM's own macOS installer put inside the app bundle into the game folder's
 * Mods, where most ADOFAI mods expect to be. The person confirms the list first; the move holds
 * the operations lock like any other change to the game folder.
 */
export function useAppMods() {
  const api = useApi();
  const cache = useQueryClient();
  const { game } = useManager();
  const selectedPath = usePreferences((state) => state.gamePath);
  const state = useAppModsStore();
  const set = useAppModsStore.setState;
  const path = game.data?.gamePath ?? selectedPath;
  const mods = game.data?.appMods ?? [];

  const move = async () => {
    if (!path || useOperations.getState().label || useAppModsStore.getState().phase === "moving")
      return;
    useOperations.setState({ label: "appMods.moving", error: null, notice: null });
    set({ confirmOpen: false, phase: "moving", failure: null, detailsOpen: false, result: null });
    try {
      const result = await api.mods.moveAppMods(path);
      await cache.cancelQueries({ queryKey: installationKey(selectedPath), exact: true });
      cache.setQueryData(installationKey(selectedPath), (previous: Installation | undefined) =>
        keepLaunch(previous, result),
      );
      await cache.invalidateQueries({ queryKey: ["logs"] });
      set({ phase: "done", result: result.appModsMove ?? { moved: 0, kept: 0 } });
    } catch (error) {
      const failure = toUmmFailure(error);
      if (failure.code === "game_running") {
        // The running check had not seen the game yet; the buttons now ask to close it.
        setGameRunning(cache, selectedPath, true);
        set({ phase: "idle" });
      } else {
        set({ phase: "failed", failure });
        // Mods moved before the failure stay moved; the status says how many are left.
        void cache.invalidateQueries({ queryKey: installationKey(selectedPath) });
      }
    } finally {
      useOperations.setState({ label: null });
    }
  };

  return {
    ...state,
    path,
    mods,
    open: () => set({ confirmOpen: true }),
    close: () => set({ confirmOpen: false }),
    move,
    later: () => set({ dismissed: true }),
    retry: () => {
      set({ detailsOpen: false });
      return move();
    },
    dismiss: () => set({ phase: "idle", failure: null, detailsOpen: false, dismissed: true }),
    openDetails: () => set({ detailsOpen: true }),
    closeDetails: () => set({ detailsOpen: false }),
    finish: () => set({ phase: "idle", result: null }),
  };
}
