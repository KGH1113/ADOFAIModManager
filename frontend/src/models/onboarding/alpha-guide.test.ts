import { describe, expect, it } from "vitest";
import {
  alphaGuideSteps,
  sceneStep,
  spotlightAspect,
  spotlightView,
  steamScreens,
} from "./alpha-guide";

/** Projects a screenshot point through the layer transform into frame percentages. */
function project(
  view: ReturnType<typeof spotlightView>,
  screen: { width: number; height: number },
  x: number,
  y: number,
) {
  const layerHeight = (screen.height / screen.width) * spotlightAspect;
  return {
    x: view.image.x + view.image.scale * (x / screen.width) * 100,
    y:
      (view.image.y / 100) * layerHeight * 100 +
      view.image.scale * (y / screen.height) * layerHeight * 100,
  };
}

describe("alpha guide spotlight", () => {
  it("walks through the Steam switch in order", () => {
    expect(alphaGuideSteps.map((step) => step.key)).toEqual([
      "properties",
      "betas",
      "code",
      "select",
      "update",
    ]);
  });
  it("centers each focus region and keeps it inside the frame", () => {
    for (const step of alphaGuideSteps) {
      const screen = steamScreens[step.screen];
      const view = spotlightView(screen, step.focus, step.target);
      const { focus } = step;
      const center = project(view, screen, focus.x + focus.width / 2, focus.y + focus.height / 2);
      expect(center.x).toBeCloseTo(50);
      expect(center.y).toBeCloseTo(50);
      const start = project(view, screen, focus.x, focus.y);
      const end = project(view, screen, focus.x + focus.width, focus.y + focus.height);
      expect(start.x).toBeGreaterThanOrEqual(-1e-9);
      expect(start.y).toBeGreaterThanOrEqual(-1e-9);
      expect(end.x).toBeLessThanOrEqual(100 + 1e-9);
      expect(end.y).toBeLessThanOrEqual(100 + 1e-9);
    }
  });
  it("draws the target where the scaled screenshot shows it", () => {
    for (const step of alphaGuideSteps) {
      const screen = steamScreens[step.screen];
      const view = spotlightView(screen, step.focus, step.target);
      const corner = project(view, screen, step.target.x, step.target.y);
      expect(view.target.left).toBeCloseTo(corner.x);
      expect(view.target.top).toBeCloseTo(corner.y);
      const far = project(
        view,
        screen,
        step.target.x + step.target.width,
        step.target.y + step.target.height,
      );
      expect(view.target.left + view.target.width).toBeCloseTo(far.x);
      expect(view.target.top + view.target.height).toBeCloseTo(far.y);
    }
  });
  it("highlights controls that exist in the screenshots", () => {
    for (const { screen, focus, target } of alphaGuideSteps) {
      const size = steamScreens[screen];
      expect(target.x).toBeGreaterThanOrEqual(Math.max(0, focus.x));
      expect(target.y).toBeGreaterThanOrEqual(Math.max(0, focus.y));
      expect(target.x + target.width).toBeLessThanOrEqual(
        Math.min(size.width, focus.x + focus.width),
      );
      expect(target.y + target.height).toBeLessThanOrEqual(
        Math.min(size.height, focus.y + focus.height),
      );
    }
  });
  it("parks a hidden screenshot on the step that shows it next", () => {
    expect(sceneStep("versions", 0)).toBe(1);
    expect(sceneStep("versions", 3)).toBe(3);
    expect(sceneStep("versions", 4)).toBe(3);
    expect(sceneStep("library", 0)).toBe(4);
    expect(sceneStep("properties", 4)).toBe(0);
  });
});
