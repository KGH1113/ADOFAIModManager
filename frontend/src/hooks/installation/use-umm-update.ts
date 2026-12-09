import { useQueryClient } from "@tanstack/react-query";
import { useApi } from "@/api/app-api-provider";
import { useManager } from "@/app/manager-provider";
import { toUmmFailure } from "@/models/installation/umm-update-failure";
import { installationKey, setGameRunning } from "@/state/installation/installation-queries";
import { type UmmUpdateSource, useUmmUpdateStore } from "@/state/installation/umm-update-store";
import { useOperations } from "@/state/operations/operations-store";
import { usePreferences } from "@/state/preferences/preferences-store";

/**
 * Runs the UMM update and keeps its progress in one place, so the toast,
 * the install page and welcome all show the same state.
 */
export function useUmmUpdate() {
  const api = useApi();
  const cache = useQueryClient();
  const { game } = useManager();
  const selectedPath = usePreferences((state) => state.gamePath);
  const state = useUmmUpdateStore();
  const path = game.data?.gamePath ?? selectedPath;
  const set = useUmmUpdateStore.setState;

  const run = async (source: UmmUpdateSource, elevated = false) => {
    if (!path || useOperations.getState().label) return;
    useOperations.setState({ label: "umm.update.running", error: null, notice: null });
    set({ phase: "updating", source, failure: null, elevated, detailsOpen: false });
    try {
      const result = await api.installation.execute(path, "update", { elevated });
      cache.setQueryData(installationKey(selectedPath), result);
      await cache.invalidateQueries({ queryKey: ["logs"] });
      set({ phase: "done" });
      // The toast says it is done; a page shows the usual completion notice.
      if (source === "page") useOperations.getState().setNotice("umm.update.done");
    } catch (error) {
      const failure = toUmmFailure(error);
      if (failure.code === "game_running") {
        // The running check had not seen the game yet. The update buttons now ask to close
        // it and come back once the check sees it quit.
        setGameRunning(cache, selectedPath, true);
        set({ phase: "idle" });
      } else set({ phase: "failed", failure, detailsOpen: source === "page" });
    } finally {
      useOperations.setState({ label: null });
    }
  };

  return {
    ...state,
    path,
    start: (source: UmmUpdateSource) => run(source),
    retry: () => run(state.source, state.elevated),
    retryElevated: () => run(state.source, true),
    cancel: () => set({ phase: "idle", failure: null }),
    dismiss: () => set({ phase: "idle", failure: null, dismissed: true, detailsOpen: false }),
    openDetails: () => set({ detailsOpen: true }),
    closeDetails: () =>
      // A page shows its own update button again; the toast keeps the failure until it is closed.
      set(
        state.source === "page"
          ? { detailsOpen: false, phase: "idle", failure: null }
          : { detailsOpen: false },
      ),
    finish: () => set({ phase: "idle" }),
  };
}
