import { create } from "zustand";
import type { UmmFailure } from "@/models/installation/umm-update-failure";

export type AppModsPhase = "idle" | "moving" | "done" | "failed";

interface AppModsState {
  phase: AppModsPhase;
  /** The confirmation that lists the mods before they move. */
  confirmOpen: boolean;
  failure: UmmFailure | null;
  detailsOpen: boolean;
  /** "Later" hides the toast until the next launch; the mods page still offers the move. */
  dismissed: boolean;
  /** What the last move did, for the finished toast. */
  result: { moved: number; kept: number } | null;
}

export const initialAppModsState: AppModsState = {
  phase: "idle",
  confirmOpen: false,
  failure: null,
  detailsOpen: false,
  dismissed: false,
  result: null,
};

/** The move of the mods inside the macOS app bundle, shared by the toast, the mods page and the dialogs. */
export const useAppModsStore = create<AppModsState>(() => ({ ...initialAppModsState }));
