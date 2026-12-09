import { create } from "zustand";
import type { UmmFailure } from "@/models/installation/umm-update-failure";

export type UmmUpdatePhase = "idle" | "waiting" | "updating" | "done" | "failed";
/** Where the player started the update: the toast, or a page with its own update button. */
export type UmmUpdateSource = "toast" | "page";

interface UmmUpdateState {
  phase: UmmUpdatePhase;
  source: UmmUpdateSource;
  failure: UmmFailure | null;
  /** The waiting update should run with administrator rights once the game closes. */
  elevated: boolean;
  /** "Later" hides the toast until the next launch. */
  dismissed: boolean;
  detailsOpen: boolean;
}

export const initialUmmUpdateState: UmmUpdateState = {
  phase: "idle",
  source: "toast",
  failure: null,
  elevated: false,
  dismissed: false,
  detailsOpen: false,
};

export const useUmmUpdateStore = create<UmmUpdateState>(() => initialUmmUpdateState);
