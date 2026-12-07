import { describe, expect, it, vi } from "vitest";
import {
  elementNoteHandSlot,
  elementNoteKeyLabel,
  elementNoteKeyName,
  elementNoteKeysComplete,
  elementNoteKeysFrom,
  elementNoteLayout,
  seedElementNote,
} from "./element-note-keys";
import { keySlotGuide } from "./key-bindings";

describe("ElementNote keys", () => {
  it("starts a never-run ElementNote on 10K hands and no foot keys, and leaves others alone", async () => {
    const saveKeys = vi.fn(async () => {});
    await seedElementNote({ loadKeys: async () => ({ tab: null, layouts: {} }), saveKeys });
    expect(saveKeys).toHaveBeenCalledWith(
      "hand-10k",
      ["TAB", "1", "2", "E", "P", "EQUALS", "BACKSPACE", "BACKSLASH", "SPACE", "21"],
      "foot-0k",
    );
    saveKeys.mockClear();
    await seedElementNote({ loadKeys: async () => ({ tab: "hand-16k", layouts: {} }), saveKeys });
    expect(saveKeys).not.toHaveBeenCalled();
  });
  it("names keys the way ElementNote does and labels them as its keys show", () => {
    expect(elementNoteKeyName("KeyE")).toBe("E");
    expect(elementNoteKeyName("Equal")).toBe("EQUALS");
    expect(elementNoteKeyName("AltRight")).toBe("21");
    expect(elementNoteKeyName("ControlRight")).toBe("25");
    expect(elementNoteKeyName("Fn")).toBeNull();
    expect(elementNoteKeyLabel("21")).toBe("RAlt");
    expect(elementNoteKeyLabel("BACKSPACE")).toBe("Back");
    expect(elementNoteKeyLabel("UNKNOWN KEY")).toBe("UNKNOWN KEY");
    expect(elementNoteKeyLabel("")).toBe("—");
  });
  it("starts from the first-install keys and keeps saved tabs of the same size", () => {
    const fresh = elementNoteKeysFrom({ tab: null, layouts: {} });
    expect(fresh.tab).toBe("hand-10k");
    expect(fresh.layouts["hand-4k"]).toEqual(["2", "E", "P", "EQUALS"]);
    const saved = elementNoteKeysFrom({
      tab: "hand-4k",
      layouts: { "hand-4k": ["D", "F", "J", "K"], "hand-8k": ["A"] },
    });
    expect(saved.tab).toBe("hand-4k");
    expect(saved.layouts["hand-4k"]).toEqual(["D", "F", "J", "K"]);
    expect(saved.layouts["hand-8k"]).toHaveLength(8);
    expect(elementNoteKeysFrom({ tab: "foot-2k", layouts: {} }).tab).toBe("hand-10k");
    expect(elementNoteKeysComplete("hand-4k", ["D", "", "J", "K"])).toBe(false);
  });
  it("lays keys out as ElementNote draws them and finds the finger for each", () => {
    expect(elementNoteLayout("hand-10k")).toMatchObject({ width: 562, height: 136 });
    expect(elementNoteLayout("hand-10k").keys[8]).toMatchObject({ x: 142, y: 71, width: 136 });
    const finger = (tab: "hand-16k" | "hand-12k", slot: number) =>
      keySlotGuide(tab === "hand-16k" ? 16 : 12, elementNoteHandSlot(tab, slot)).label;
    expect(
      ["CAPS LOCK", "LEFT CTRL", "C", "SPACE", "21", "DOT", "25", "RETURN"].map((_, index) =>
        finger("hand-16k", 8 + index),
      ),
    ).toEqual([
      "leftEdge",
      "leftEdge",
      "leftThumb",
      "leftThumb",
      "rightThumb",
      "rightThumb",
      "rightEdge",
      "rightEdge",
    ]);
    expect(finger("hand-12k", 9)).toBe("leftThumb");
    expect(finger("hand-12k", 10)).toBe("rightThumb");
  });
});
