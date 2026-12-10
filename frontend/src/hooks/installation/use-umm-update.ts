import { useQueryClient } from "@tanstack/react-query";
import { useApi } from "@/api/app-api-provider";
import type { ExecuteOptions } from "@/api/installation/installation-api";
import { useManager } from "@/app/manager-provider";
import type { Installation } from "@/models/installation/installation-model";
import { canWriteLaunchOption } from "@/models/installation/launch-option";
import { toUmmFailure } from "@/models/installation/umm-update-failure";
import { startGameLaunch } from "@/state/installation/game-launch-store";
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
/** One Steam check may not hold the quit wait up; an unanswered one counts as still running. */
const STEAM_CHECK_MS = 4_000;
/** How long Steam gets to come back after AMM starts it again. */
export const STEAM_RETURN_TIMEOUT_MS = 30_000;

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
 *
 * The whole Steam step holds the operations lock, so no other action can slip in between
 * closing Steam and writing the option.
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
  const steamRunning = () =>
    Promise.race([api.installation.isSteamRunning(), wait(STEAM_CHECK_MS).then(() => true)]).catch(
      () => true,
    );
  const reserve = () => {
    if (useOperations.getState().label) return false;
    useOperations.setState({ label: labels[store().kind], error: null, notice: null });
    set({ reserved: true });
    return true;
  };
  const release = () => {
    if (!store().reserved) return;
    set({ reserved: false });
    useOperations.setState({ label: null });
  };
  const account = () => (store().accountPath === path ? store().accountId : null);
  /**
   * Starts Steam and watches it come back without holding anything up; welcome says so when it
   * does not. An unanswered check counts as running, so a slow check never raises the alarm.
   */
  const reopenSteam = async () => {
    set({ steamNotBack: false });
    await ignore(api.desktop.openSystemLink("steam_open", path));
    void (async () => {
      const deadline = Date.now() + STEAM_RETURN_TIMEOUT_MS;
      while (Date.now() < deadline) {
        await wait(STEAM_QUIT_POLL_MS);
        if (await steamRunning()) return;
      }
      set({ steamNotBack: true });
    })();
  };

  const run = async (options: ExecuteOptions) => {
    const { kind, source, elevated, quitSteam, launchAfter } = store();
    if (!path) return;
    if (!store().reserved && !reserve()) return;
    set({ phase: "updating", failure: null, detailsOpen: false, dialog: null });
    if (quitSteam) set({ step: "install" });
    try {
      const result: Installation =
        kind === "option"
          ? await api.installation.setLaunchOption(path, account())
          : await api.installation.execute(path, kind, {
              elevated,
              ...options,
              ...(account() ? { accountId: account() } : {}),
            });
      await cache.cancelQueries({ queryKey: installationKey(selectedPath), exact: true });
      cache.setQueryData(installationKey(selectedPath), result);
      await cache.invalidateQueries({ queryKey: ["logs"] });
      const launch = result.launchResult;
      const manual =
        launch?.outcome === "manual" ||
        (launch?.outcome === "skipped" && !!result.launch?.required) ||
        (launchAfter && result.launch?.state !== "set");
      if (quitSteam) set({ step: "relaunch" });
      if (launchAfter && !manual) {
        // The game URI opens Steam itself. Opening the Steam home first can swallow the game URI
        // while the client initializes, so send only the game URI on this path.
        const dispatched = await startGameLaunch(api, path, false);
        if (!dispatched && quitSteam) await reopenSteam();
      } else if (quitSteam) await reopenSteam();
      set({
        // Writing only the option did nothing when it has to be pasted, so there is nothing to finish.
        phase: manual && kind === "option" ? "idle" : "done",
        completed: kind,
        step: null,
        quitSteam: false,
        restoreInexact: !result.gameFilesRestored,
        manualReason: manual ? (launch?.reason ?? result.launch?.reason ?? "skipped") : null,
        dialog: manual ? "manual" : null,
        launchAfter: false,
      });
      // The toast says it is done; a page shows the usual completion notice.
      if (source === "page" && !manual)
        useOperations
          .getState()
          .setNotice(
            kind === "update"
              ? "umm.update.done"
              : kind === "option"
                ? "launch.toast.optionDone"
                : "operation.complete",
          );
    } catch (error) {
      const failure = toUmmFailure(error);
      // Steam was closed for this run: start it again even though it failed. A retry closes it again.
      if (quitSteam) await reopenSteam();
      set({ step: null, quitSteam: false });
      if (failure.code === "game_running") {
        // The running check had not seen the game yet. The update buttons now ask to close
        // it and come back once the check sees it quit.
        setGameRunning(cache, selectedPath, true);
        set({ phase: "idle" });
      } else set({ phase: "failed", failure, detailsOpen: source === "page" });
    } finally {
      release();
    }
  };

  /** After the account is known: close Steam if it runs, then write the option with the install. */
  const proceed = async (fresh = false) => {
    if (await steamRunning()) {
      // The person may have changed the option in Steam since the last status: the dialog shows
      // what is there now. The engine reads it again before writing either way.
      if (!fresh && path) {
        try {
          const current = await api.installation.load(path, account());
          await cache.cancelQueries({ queryKey: installationKey(selectedPath), exact: true });
          cache.setQueryData(installationKey(selectedPath), current);
        } catch {
          // The dialog keeps what was read before.
        }
      }
      return set({ dialog: "quit" });
    }
    return run({ launchOption: { accountId: account() } });
  };

  const start = async (
    source: UmmUpdateSource,
    kind: UmmUpdateKind = "update",
    launchAfter = false,
    retry = false,
  ) => {
    if (!path || useOperations.getState().label || store().starting) return;
    if (store().phase === "updating" || store().dialog) return;
    const launch = game.data?.launch;
    set({
      source,
      kind,
      launchAfter,
      failure: null,
      manualReason: null,
      restoreInexact: false,
      completed: null,
      steamNotBack: false,
      // A retry keeps administrator rights, the picked account and the promise to restart Steam.
      ...(retry ? {} : { elevated: false, quitSteam: false }),
    });
    if (!canWriteLaunchOption(launch)) {
      // Windows, a launch option already in place, or one AMM cannot write: the engine reports
      // which, and a manual one opens the paste dialog afterwards.
      return run({});
    }
    if (launch?.accountAmbiguous && !account()) return set({ dialog: "account" });
    set({ starting: true });
    try {
      return await proceed();
    } finally {
      set({ starting: false });
    }
  };

  /** Closes Steam and waits for it; the dialog for closing it by hand opens if it stays. */
  const quitSteam = async () => {
    set({ dialog: null });
    if (!reserve()) return;
    set({ phase: "updating", step: "quit", quitSteam: true });
    await ignore(api.desktop.openSystemLink("steam_exit", path));
    const deadline = Date.now() + STEAM_QUIT_TIMEOUT_MS;
    while (Date.now() < deadline) {
      await wait(STEAM_QUIT_POLL_MS);
      if (await steamRunning()) continue;
      if (store().step === "quit") return run({ launchOption: { accountId: account() } });
      await reopenSteam();
      set({ quitSteam: false });
      return release();
    }
    // quitSteam stays set: once the person closes Steam and retries, AMM still starts it again.
    if (store().step === "quit") set({ phase: "idle", step: null, dialog: "stillOpen" });
    else set({ quitSteam: false });
    release();
  };

  return {
    ...state,
    path,
    start,
    quitSteam,
    /** Remembers the account for this game and reads its own launch option before going on. */
    pickAccount: async (accountId: string) => {
      if (!path || store().starting) return;
      set({ accountId, accountPath: path, starting: true, dialog: null });
      try {
        let current: Installation | undefined;
        try {
          current = await api.installation.load(path, accountId);
        } catch {
          // The confirmation shows what was read before; the engine reads it again when writing.
        }
        if (current) {
          await cache.cancelQueries({ queryKey: installationKey(selectedPath), exact: true });
          cache.setQueryData(installationKey(selectedPath), current);
        }
        if (!current || canWriteLaunchOption(current.launch)) return await proceed(!!current);
        const { kind, launchAfter } = store();
        if (kind !== "option") return await run({});
        set({ phase: "idle", launchAfter: false });
        if (current.launch?.state !== "set")
          return set({ dialog: "manual", manualReason: current.launch?.reason ?? "skipped" });
        if (launchAfter) await startGameLaunch(api, path);
      } finally {
        set({ starting: false });
      }
    },
    /** Installs without the launch option and shows how to paste it in Steam. */
    pasteInstead: () => {
      set({ dialog: null });
      if (store().kind === "option") return set({ dialog: "manual", manualReason: "skipped" });
      return run({ launchOption: false });
    },
    openManual: (reason: string | null) =>
      set({ dialog: "manual", manualReason: reason ?? "skipped" }),
    closeDialog: () => {
      const { phase, dialog } = store();
      set({ dialog: null, ...(dialog === "manual" ? {} : { launchAfter: false }) });
      if (dialog !== "manual" && phase === "idle") set({ step: null });
    },
    cancelQuit: () => set({ phase: "idle", step: null, launchAfter: false }),
    /** Starts Steam again by hand after AMM could not. */
    openSteam: reopenSteam,
    retry: () => {
      const { source, kind, launchAfter } = store();
      set({ detailsOpen: false, phase: "idle", dialog: null });
      return start(source, kind, launchAfter, true);
    },
    retryElevated: () => {
      set({ elevated: true });
      return run({});
    },
    cancel: () => set({ phase: "idle", failure: null, launchAfter: false }),
    dismiss: () =>
      set({
        phase: "idle",
        failure: null,
        dismissed: true,
        detailsOpen: false,
        launchAfter: false,
      }),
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
