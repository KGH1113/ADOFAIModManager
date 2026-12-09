import { useQueryClient } from "@tanstack/react-query";
import { useApi } from "@/api/app-api-provider";
import type { ExecuteOptions } from "@/api/installation/installation-api";
import { useManager } from "@/app/manager-provider";
import type { Installation } from "@/models/installation/installation-model";
import { canWriteLaunchOption } from "@/models/installation/launch-option";
import { toUmmFailure } from "@/models/installation/umm-update-failure";
import { installationKey, setGameRunning } from "@/state/installation/installation-queries";
import {
  type UmmUpdateKind,
  type UmmUpdateSource,
  useUmmUpdateStore,
} from "@/state/installation/umm-update-store";
import { useOperations } from "@/state/operations/operations-store";
import { usePreferences } from "@/state/preferences/preferences-store";

/** How long Steam gets to quit before the person is asked to close it themselves. */
export const STEAM_QUIT_TIMEOUT_MS = 30_000;
const STEAM_QUIT_POLL_MS = 1_000;

const labels: Record<UmmUpdateKind, string> = {
  update: "umm.update.running",
  install: "onboarding.umm.install",
  repair: "onboarding.umm.install",
  option: "launch.running",
};

const wait = (ms: number) => new Promise((resolve) => window.setTimeout(resolve, ms));

/**
 * Runs the UMM update (or an install, or only Steam's launch option) and keeps its progress in
 * one place, so the toast, the install page and the sidebar show the same state. On macOS and
 * Linux it first picks the Steam account when there are several, closes Steam, and starts Steam
 * again afterwards, because Steam overwrites its launch options when it quits.
 */
export function useUmmUpdate() {
  const api = useApi();
  const cache = useQueryClient();
  const { game } = useManager();
  const selectedPath = usePreferences((state) => state.gamePath);
  const state = useUmmUpdateStore();
  const path = game.data?.gamePath ?? selectedPath;
  const set = useUmmUpdateStore.setState;
  const store = useUmmUpdateStore.getState;
  const ignore = (promise: Promise<void>) => promise.catch(() => {});

  const run = async (options: ExecuteOptions) => {
    const { kind, source, elevated, accountId } = store();
    if (!path) return;
    if (useOperations.getState().label) return;
    useOperations.setState({ label: labels[kind], error: null, notice: null });
    set({ phase: "updating", failure: null, detailsOpen: false, dialog: null });
    if (store().quitSteam) set({ step: "install" });
    try {
      const result: Installation =
        kind === "option"
          ? await api.installation.setLaunchOption(path, accountId)
          : await api.installation.execute(path, kind, { elevated, ...options });
      cache.setQueryData(installationKey(selectedPath), result);
      await cache.invalidateQueries({ queryKey: ["logs"] });
      if (store().quitSteam) {
        set({ step: "relaunch" });
        await ignore(api.desktop.openSystemLink("steam_open"));
      }
      const launch = result.launchResult;
      const manual =
        !!launch &&
        (launch.outcome === "manual" ||
          (launch.outcome === "skipped" && !!result.launch?.required));
      set({
        phase: "done",
        completed: kind,
        step: null,
        quitSteam: false,
        restoreInexact: !result.gameFilesRestored,
        manualReason: manual ? (launch?.reason ?? "skipped") : null,
        dialog: manual ? "manual" : null,
      });
      if (store().launchAfter && !manual) await ignore(api.desktop.openSystemLink("steam_run"));
      set({ launchAfter: false });
      // The toast says it is done; a page shows the usual completion notice.
      if (source === "page" && !manual)
        useOperations
          .getState()
          .setNotice(kind === "update" ? "umm.update.done" : "operation.complete");
    } catch (error) {
      const failure = toUmmFailure(error);
      const quit = store().quitSteam;
      set({ step: null, quitSteam: false, launchAfter: false });
      if (quit) await ignore(api.desktop.openSystemLink("steam_open"));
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

  /** After the account is known: close Steam if it runs, then write the option with the install. */
  const proceed = async () => {
    const steamRunning = await api.installation.isSteamRunning().catch(() => true);
    if (steamRunning) return set({ dialog: "quit" });
    return run({ launchOption: { accountId: store().accountId } });
  };

  const start = async (
    source: UmmUpdateSource,
    kind: UmmUpdateKind = "update",
    launchAfter = false,
  ) => {
    if (!path || useOperations.getState().label) return;
    const launch = game.data?.launch;
    set({
      source,
      kind,
      launchAfter,
      elevated: false,
      failure: null,
      manualReason: null,
      restoreInexact: false,
      completed: null,
    });
    if (!canWriteLaunchOption(launch)) {
      // Windows, a launch option already in place, or one AMM cannot write: the engine reports
      // which, and a manual one opens the paste dialog afterwards.
      return run({});
    }
    if (launch?.accountAmbiguous && !store().accountId) return set({ dialog: "account" });
    return proceed();
  };

  /** Closes Steam and waits for it; the dialog for closing it by hand opens if it stays. */
  const quitSteam = async () => {
    set({ dialog: null, phase: "updating", step: "quit", quitSteam: true });
    await ignore(api.desktop.openSystemLink("steam_exit"));
    const deadline = Date.now() + STEAM_QUIT_TIMEOUT_MS;
    while (Date.now() < deadline) {
      await wait(STEAM_QUIT_POLL_MS);
      if (store().phase !== "updating" || store().step !== "quit") return;
      const running = await api.installation.isSteamRunning().catch(() => true);
      if (!running) return run({ launchOption: { accountId: store().accountId } });
    }
    set({ phase: "idle", step: null, quitSteam: false, dialog: "stillOpen" });
  };

  return {
    ...state,
    path,
    start,
    quitSteam,
    pickAccount: (accountId: string) => {
      set({ accountId, dialog: null });
      return proceed();
    },
    /** Installs without the launch option and shows how to paste it in Steam. */
    pasteInstead: () => {
      set({ dialog: null, quitSteam: false });
      if (store().kind === "option") return set({ dialog: "manual", manualReason: "skipped" });
      return run({ launchOption: false });
    },
    openManual: (reason: string | null) =>
      set({ dialog: "manual", manualReason: reason ?? "skipped" }),
    closeDialog: () => {
      // Leaving the Steam steps before the engine ran puts the button back.
      const { phase, dialog } = store();
      set({ dialog: null, launchAfter: dialog === "manual" ? store().launchAfter : false });
      if (dialog !== "manual" && phase === "idle") set({ step: null });
    },
    cancelQuit: () => set({ phase: "idle", step: null, quitSteam: false }),
    retry: () => {
      const { source, kind, launchAfter } = store();
      set({ detailsOpen: false });
      return start(source, kind, launchAfter);
    },
    retryElevated: () => {
      set({ elevated: true });
      return run({});
    },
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
