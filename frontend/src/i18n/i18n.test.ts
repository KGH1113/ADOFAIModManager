import { describe, expect, it } from "vitest";
import i18n, { resolveLanguage } from "./i18n";

const [en, es, ko, zh] = ["en", "es", "ko", "zh"].map((lang) =>
  i18n.getResourceBundle(lang, "translation"),
);

describe("localization", () => {
  it("keeps all supported languages in sync", () => {
    expect(Object.keys(en).sort()).toEqual(Object.keys(ko).sort());
    expect(Object.keys(es).sort()).toEqual(Object.keys(en).sort());
    expect(Object.keys(zh).sort()).toEqual(Object.keys(ko).sort());
  });
  it("uses factual setup copy instead of the removed slogans", () => {
    const text = Object.values(en).join(" ");
    expect(text).not.toMatch(
      /make it your rhythm|whole new rhythm|journey that feels like you|next chapter/i,
    );
  });
  it("selects Spanish", () => {
    expect(resolveLanguage("es")).toBe("es");
  });
});
