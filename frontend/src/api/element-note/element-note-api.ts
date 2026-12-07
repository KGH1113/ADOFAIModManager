import type { SavedElementNoteKeys } from "@/models/onboarding/element-note-keys";

/** ElementNote, the key viewer app that comes with Element. */
export interface ElementNoteApi {
  /** Keys ElementNote has saved, with any keys still waiting for its next start on top. */
  loadKeys(): Promise<SavedElementNoteKeys>;
  /**
   * Leaves keys for one hand tab, and optionally the foot tab to show; ElementNote
   * applies them when it next starts. A foot tab already waiting is kept.
   */
  saveKeys(tab: string, keys: string[], foot?: string): Promise<void>;
}
