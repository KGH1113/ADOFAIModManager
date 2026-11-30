export interface Rect {
  x: number;
  y: number;
  width: number;
  height: number;
}
export interface Size {
  width: number;
  height: number;
}

/** Steam screenshots used by the alpha guide, in source pixels. */
export const steamScreens = {
  properties: { width: 388, height: 206 },
  versions: { width: 840, height: 599 },
  library: { width: 790, height: 505 },
} satisfies Record<string, Size>;
export type SteamScreen = keyof typeof steamScreens;

export interface AlphaGuideStep {
  key: "properties" | "betas" | "code" | "select" | "update";
  screen: SteamScreen;
  /** Region the camera frames; it may extend past a small screenshot to avoid upscaling it. */
  focus: Rect;
  /** Control the user should click, highlighted inside the focus. */
  target: Rect;
}

export const alphaAccessCode = "thisisnotrhythmdoctor";
/** Frame aspect ratio shared by CSS (`aspect-ratio: 16 / 10`). */
export const spotlightAspect = 16 / 10;

export const alphaGuideSteps: readonly AlphaGuideStep[] = [
  {
    key: "properties",
    screen: "properties",
    focus: { x: -24, y: -20, width: 436, height: 246 },
    target: { x: 203, y: 162, width: 175, height: 37 },
  },
  {
    key: "betas",
    screen: "versions",
    focus: { x: 0, y: 79, width: 480, height: 300 },
    target: { x: 6, y: 208, width: 189, height: 43 },
  },
  {
    key: "code",
    screen: "versions",
    focus: { x: 196, y: 205, width: 630, height: 393.75 },
    // Private Versions heading, the access code field and Check Code.
    target: { x: 216, y: 484, width: 602, height: 96 },
  },
  {
    key: "select",
    screen: "versions",
    focus: { x: 212, y: 123, width: 500, height: 312.5 },
    target: { x: 219, y: 252, width: 482, height: 54 },
  },
  {
    key: "update",
    screen: "library",
    focus: { x: 0, y: 6, width: 790, height: 493.75 },
    target: { x: 39, y: 297, width: 436, height: 92 },
  },
];

/**
 * The step a screenshot shows: the active one, or while hidden the nearest step that
 * uses it, so it fades in already framed for the step that brings it back.
 */
export function sceneStep(screen: SteamScreen, active: number) {
  let nearest = -1;
  alphaGuideSteps.forEach((step, index) => {
    if (step.screen !== screen) return;
    if (nearest < 0 || Math.abs(index - active) < Math.abs(nearest - active)) nearest = index;
  });
  return nearest;
}

/**
 * Places a screenshot so `focus` is centered and fully visible in a frame of the
 * given aspect ratio, and maps `target` into the same frame.
 *
 * The image is a layer as wide as the frame, scaled from its top-left corner.
 * Its translation is a percentage of the layer box; the target rectangle is a
 * percentage of the frame box so its outline keeps a constant thickness.
 */
export function spotlightView(screen: Size, focus: Rect, target: Rect, aspect = spotlightAspect) {
  const span = Math.max(focus.width, focus.height * aspect);
  const centerX = focus.x + focus.width / 2;
  const centerY = focus.y + focus.height / 2;
  return {
    image: {
      x: (0.5 - centerX / span) * 100,
      y: (screen.width / screen.height) * (1 / (2 * aspect) - centerY / span) * 100,
      scale: screen.width / span,
    },
    target: {
      left: (0.5 + (target.x - centerX) / span) * 100,
      top: (0.5 + ((target.y - centerY) * aspect) / span) * 100,
      width: (target.width / span) * 100,
      height: ((target.height * aspect) / span) * 100,
    },
  };
}
