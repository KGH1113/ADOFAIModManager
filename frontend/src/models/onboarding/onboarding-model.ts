export const onboardingSteps = [
  "welcome",
  "experience",
  "alpha",
  "installation",
  "modSettings",
  "route",
  "element",
  "elementKeys",
  "jrp",
  "keyBindings",
  "chatter",
  "effects",
  "tufIntro",
  "tuf",
  "more",
  "ready",
] as const;
export type OnboardingStep = (typeof onboardingSteps)[number];
/** How the recommended mods are installed: Element alone, JRP with separate mods, or none. */
export type OnboardingRoute = "element" | "jrp" | "skip";
/** The introductions a route shows after its mods are installed. */
const routeSteps: Record<OnboardingRoute, readonly OnboardingStep[]> = {
  element: ["element", "elementKeys"],
  jrp: ["jrp", "keyBindings", "chatter", "effects"],
  skip: [],
};
export interface OnboardingState {
  step: OnboardingStep;
  readyBack: OnboardingStep;
  route?: OnboardingRoute;
}
export type OnboardingEvent =
  | "continue"
  | "returning"
  | "new"
  | "next"
  | "defer"
  | "back"
  | `route:${OnboardingRoute}`;
/** The route in effect, also before one is picked: the recommended one. */
export const routeOf = (state: OnboardingState): OnboardingRoute =>
  state.route ?? (routeSteps.jrp.includes(state.step) ? "jrp" : "element");
export const setupSteps = (
  alphaInstalled: boolean,
  jrpInstalled = true,
  route: OnboardingRoute = "element",
) =>
  onboardingSteps.filter((step) => {
    if (step === "alpha") return !alphaInstalled;
    if (step === "keyBindings" && !jrpInstalled) return false;
    const owner = (Object.keys(routeSteps) as OnboardingRoute[]).find((key) =>
      routeSteps[key].includes(step),
    );
    return !owner || owner === route;
  });
export function transition(
  state: OnboardingState,
  event: OnboardingEvent,
  alphaInstalled = false,
  jrpInstalled = true,
): OnboardingState {
  const sequence = setupSteps(alphaInstalled, jrpInstalled, routeOf(state));
  switch (event) {
    case "continue":
      return state.step === "welcome" ? { ...state, step: "experience" } : state;
    case "returning":
      return { step: "ready", readyBack: "experience" };
    case "new":
      return { step: alphaInstalled ? "installation" : "alpha", readyBack: "experience" };
    case "defer":
      return { ...state, step: "ready", readyBack: state.step };
    case "route:element":
    case "route:jrp":
    case "route:skip": {
      const route = event.slice("route:".length) as OnboardingRoute;
      const steps = setupSteps(alphaInstalled, jrpInstalled, route);
      return { step: steps[steps.indexOf("route") + 1], readyBack: "route", route };
    }
    case "next":
      return {
        ...state,
        step:
          state.step === "alpha"
            ? "installation"
            : sequence[Math.min(sequence.indexOf(state.step) + 1, sequence.length - 1)],
        readyBack: state.step,
      };
    case "back":
      return {
        ...state,
        step:
          state.step === "ready"
            ? state.readyBack
            : sequence[Math.max(1, sequence.indexOf(state.step) - 1)],
      };
  }
}
export interface RecommendedMod {
  installedId: string;
  name: string;
  slug: string;
  dependencies?: RecommendationKey[];
}
export const recommendations = {
  jalib: { installedId: "JALib", name: "JALib", slug: "jalib" },
  jrp: {
    installedId: "JipperResourcePack",
    name: "JipperResourcePack",
    slug: "jrp",
    dependencies: ["jalib"],
  },
  chatter: {
    installedId: "KeyboardChatterBlocker",
    name: "Keyboard Chatter Blocker",
    slug: "keyboardchatterblocker",
  },
  tufLite: {
    installedId: "TUFHelperLite",
    name: "TUFHelperLite",
    slug: "tufhelperlite",
  },
  tuf: { installedId: "TUFHelper", name: "TUFHelper", slug: "tufhelper" },
  countdown: {
    installedId: "EnhancedCountdown",
    name: "Enhanced Countdown",
    slug: "enhanced-countdown",
  },
  calibration: {
    installedId: "BetterCalibration",
    name: "Better Calibration",
    slug: "bettercalibration",
    dependencies: ["jalib"],
  },
  youtube: { installedId: "YouTubeStream", name: "YouTubeStream", slug: "youtubestream" },
  effects: {
    installedId: "EnhancedEffectRemover",
    name: "Enhanced Effect Remover",
    slug: "enhancedeffectremover",
  },
  ipc: { installedId: "AdofaiIpc", name: "ADOFAI IPC", slug: "adofaiipc" },
  element: { installedId: "Element", name: "Element", slug: "element" },
} satisfies Record<string, RecommendedMod>;
export type RecommendationKey =
  | "jalib"
  | "element"
  | "jrp"
  | "chatter"
  | "tufLite"
  | "tuf"
  | "countdown"
  | "calibration"
  | "youtube"
  | "effects"
  | "ipc";
/** The mods each route installs one page at a time, in order. */
export const routeMods: Record<OnboardingRoute, readonly RecommendationKey[]> = {
  element: ["element"],
  jrp: ["jrp", "chatter", "effects"],
  skip: [],
};
const moreMods: RecommendationKey[] = ["countdown", "calibration", "youtube", "effects"];
/** The JRP route offers the effect remover on its own page, and an active Element covers it. */
export const moreModsFor = (route: OnboardingRoute, elementEnabled: boolean) =>
  route === "jrp" || elementEnabled ? moreMods.filter((key) => key !== "effects") : moreMods;
export type OnboardingSetup =
  | "jrp-defaults"
  | "chatter-defaults"
  | "jrp-key-sync"
  | "tuf-overlay"
  | "countdown-defaults";
