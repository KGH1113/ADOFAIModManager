import { create } from "zustand";
import type { UmmFailure } from "@/models/installation/umm-update-failure";

export type UmmUpdatePhase = "idle" | "updating" | "done" | "failed";
/** Where the player started the update: the toast, or a page with its own update button. */
export type UmmUpdateSource = "toast" | "page";
/** The UMM update, a first install or repair, or only Steam's launch option. */
export type UmmUpdateKind = "update" | "install" | "repair" | "option";
/** Where a run that writes Steam's launch option stands. */
export type LaunchStep = "quit" | "install" | "relaunch";
/** The Steam dialogs a macOS or Linux run can need before or after the engine works. */
export type LaunchDialog = "account" | "quit" | "stillOpen" | "manual";

interface UmmUpdateState {
  phase: UmmUpdatePhase;
  source: UmmUpdateSource;
  kind: UmmUpdateKind;
  failure: UmmFailure | null;
  /** The last attempt ran with administrator rights, so a retry does too. */
  elevated: boolean;
  /** "Later" hides the toast until the next launch. */
  dismissed: boolean;
  detailsOpen: boolean;
  step: LaunchStep | null;
  dialog: LaunchDialog | null;
  /** The Steam account the person picked when there was more than one, for `accountPath`'s game. */
  accountId: string | null;
  accountPath: string | null;
  /** This run holds the operations lock, from closing Steam until the engine is done. */
  reserved: boolean;
  /** The first Steam check of a start is under way; a second start waits for it. */
  starting: boolean;
  /** AMM closed Steam for this run, so it starts Steam again at the end. */
  quitSteam: boolean;
  /** Why the person has to paste the launch option: an engine reason, or "skipped". */
  manualReason: string | null;
  /** The old patch could only be removed in place; the install page suggests Steam's file check. */
  restoreInexact: boolean;
  /** Starts the game once the run is done, for "add the option and launch" from the sidebar. */
  launchAfter: boolean;
  /** The last run that finished, kept after the toast hides so the install page can say so. */
  completed: UmmUpdateKind | null;
  /** AMM started Steam again after its run, but Steam did not come back in time. */
  steamNotBack: boolean;
  /** Set by welcome: the paste dialog then goes on to its next step instead of only closing. */
  manualContinue: (() => void) | null;
}

export const initialUmmUpdateState: UmmUpdateState = {
  phase: "idle",
  source: "toast",
  kind: "update",
  failure: null,
  elevated: false,
  dismissed: false,
  detailsOpen: false,
  step: null,
  dialog: null,
  accountId: null,
  accountPath: null,
  reserved: false,
  starting: false,
  quitSteam: false,
  manualReason: null,
  restoreInexact: false,
  launchAfter: false,
  completed: null,
  steamNotBack: false,
  manualContinue: null,
};

/** The Steam account picked for a game outlives the app, so its launch option reads the same next time. */
const ACCOUNT_KEY = "adofai-mod-manager.steam-account.v1";

function savedAccount(): Pick<UmmUpdateState, "accountId" | "accountPath"> {
  try {
    const value = JSON.parse(localStorage.getItem(ACCOUNT_KEY) ?? "null");
    if (typeof value?.id === "string" && typeof value?.path === "string")
      return { accountId: value.id, accountPath: value.path };
  } catch {
    // Unreadable storage only means asking for the account again.
  }
  return { accountId: null, accountPath: null };
}

export const useUmmUpdateStore = create<UmmUpdateState>(() => ({
  ...initialUmmUpdateState,
  ...savedAccount(),
}));

useUmmUpdateStore.subscribe((state, previous) => {
  if (state.accountId === previous.accountId && state.accountPath === previous.accountPath) return;
  try {
    if (state.accountId && state.accountPath)
      localStorage.setItem(
        ACCOUNT_KEY,
        JSON.stringify({ id: state.accountId, path: state.accountPath }),
      );
    else localStorage.removeItem(ACCOUNT_KEY);
  } catch {
    // The pick still holds for this session.
  }
});
