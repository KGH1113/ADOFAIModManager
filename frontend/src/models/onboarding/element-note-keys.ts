import type { ElementNoteApi } from "@/api/element-note/element-note-api";
import { elementNoteKeyNames, elementNoteViewers } from "./element-note-data";
import type { KeyViewerStyle } from "./key-bindings";

/** ElementNote's first-install hand viewers, by tab id. */
export const elementNoteTabs = ["hand-4k", "hand-8k", "hand-10k", "hand-12k", "hand-16k"] as const;
export type ElementNoteTab = (typeof elementNoteTabs)[number];

export interface ElementNoteKeys {
  tab: ElementNoteTab;
  layouts: Record<ElementNoteTab, string[]>;
}

/** What ElementNote has saved, or is about to receive, as AMM reads it. */
export interface SavedElementNoteKeys {
  tab: string | null;
  layouts: Record<string, string[]>;
}

const hands: Record<ElementNoteTab, KeyViewerStyle> = {
  "hand-4k": 4,
  "hand-8k": 8,
  "hand-10k": 10,
  "hand-12k": 12,
  "hand-16k": 16,
};
export const elementNoteHand = (tab: ElementNoteTab) => hands[tab];

// The 16K bottom row runs edge, edge, thumb, thumb, thumb, thumb, edge, edge
// from the left: JRP Key16 slots 12, 13, 8, 9, 10, 11, 14 and 15.
const sixteenBottomRow = [12, 13, 8, 9, 10, 11, 14, 15];
export function elementNoteHandSlot(tab: ElementNoteTab, slot: number) {
  return tab === "hand-16k" && slot >= 8 ? sixteenBottomRow[slot - 8] : slot;
}

const isTab = (value: string | null): value is ElementNoteTab =>
  elementNoteTabs.some((tab) => tab === value);

export const elementNoteKeyName = (code: string) => elementNoteKeyNames[code]?.[0] ?? null;

const labels = new Map(Object.values(elementNoteKeyNames).map(([name, label]) => [name, label]));
export const elementNoteKeyLabel = (name: string) => (name ? (labels.get(name) ?? name) : "—");

/** Saved keys over the first-install ones, tab by tab; a tab of another size keeps the defaults. */
export function elementNoteKeysFrom(saved: SavedElementNoteKeys): ElementNoteKeys {
  const layouts = Object.fromEntries(
    elementNoteTabs.map((tab) => {
      const defaults = elementNoteViewers[tab].keys;
      const keys = saved.layouts[tab];
      return [tab, keys?.length === defaults.length ? [...keys] : [...defaults]];
    }),
  ) as Record<ElementNoteTab, string[]>;
  return { tab: isTab(saved.tab) ? saved.tab : welcomeStart.hand, layouts };
}

/**
 * Where players who install Element through the welcome start: 10K hands and no
 * foot keys, while ElementNote alone starts on 16K hands and 4K feet.
 */
export const welcomeStart = { hand: "hand-10k", foot: "foot-0k" } as const;

/**
 * Leaves the welcome's starting viewers for an ElementNote that has never run.
 * A player who already has ElementNote settings, or keys waiting, keeps them.
 */
export async function seedElementNote(elementNote: ElementNoteApi) {
  const saved = await elementNote.loadKeys();
  if (saved.tab !== null) return;
  await elementNote.saveKeys(
    welcomeStart.hand,
    [...elementNoteViewers[welcomeStart.hand].keys],
    welcomeStart.foot,
  );
}

export function elementNoteLayout(tab: ElementNoteTab) {
  const spots = elementNoteViewers[tab].spots;
  return {
    width: Math.max(...spots.map((spot) => spot.x + spot.width)),
    height: Math.max(...spots.map((spot) => spot.y + spot.height)),
    keys: spots.map((spot, slot) => ({ slot, ...spot })),
  };
}

export const elementNoteKeysComplete = (tab: ElementNoteTab, keys: readonly string[]) =>
  keys.length === elementNoteViewers[tab].keys.length && keys.every((key) => key !== "");
