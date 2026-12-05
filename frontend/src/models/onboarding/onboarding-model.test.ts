import { describe, expect, it } from "vitest";
import {
  moreModsFor,
  type OnboardingEvent,
  type OnboardingState,
  recommendations,
  routeOf,
  setupSteps,
  transition,
} from "./onboarding-model";

const walk = (state: OnboardingState, events: OnboardingEvent[], jrpInstalled = true) =>
  events.reduce((current, event) => transition(current, event, false, jrpInstalled), state);

describe("onboarding navigation", () => {
  it("asks for a route right after UMM and walks the all-in-one route", () => {
    const start: OnboardingState = { step: "welcome", readyBack: "experience" };
    expect(transition(transition(start, "continue"), "returning").step).toBe("ready");
    let state = walk(start, ["new", "next", "next"]);
    expect(state.step).toBe("route");
    expect(transition(state, "back").step).toBe("installation");
    state = transition(state, "route:element");
    expect(state).toMatchObject({ step: "element", route: "element" });
    expect(transition(state, "back").step).toBe("route");
    const visited = [state.step];
    while (state.step !== "ready") {
      state = transition(state, "next");
      visited.push(state.step);
    }
    expect(visited).toEqual(["element", "tufIntro", "tuf", "more", "ready"]);
    expect(transition(state, "back").step).toBe("more");
    expect(
      transition(transition({ step: "installation", readyBack: "experience" }, "defer"), "back")
        .step,
    ).toBe("installation");
  });
  it("walks the JRP route with the effect remover after the chatter blocker", () => {
    let state = transition({ step: "route", readyBack: "installation" }, "route:jrp");
    expect(state).toMatchObject({ step: "modSettings", route: "jrp" });
    const visited = [state.step];
    while (state.step !== "ready") {
      state = transition(state, "next");
      visited.push(state.step);
    }
    expect(visited).toEqual([
      "modSettings",
      "jrp",
      "keyBindings",
      "chatter",
      "effects",
      "tufIntro",
      "tuf",
      "more",
      "ready",
    ]);
    expect(walk({ step: "effects", readyBack: "chatter", route: "jrp" }, ["back"]).step).toBe(
      "chatter",
    );
    expect(walk({ step: "modSettings", readyBack: "route", route: "jrp" }, ["back"]).step).toBe(
      "route",
    );
    // The JRP key layout page appears only once JRP is installed.
    expect(
      walk({ step: "jrp", readyBack: "modSettings", route: "jrp" }, ["next"], false).step,
    ).toBe("chatter");
  });
  it("keeps each route's pages out of the other route", () => {
    expect(setupSteps(true, true, "element")).not.toContain("jrp");
    expect(setupSteps(true, true, "element")).not.toContain("effects");
    expect(setupSteps(true, true, "jrp")).not.toContain("element");
    expect(routeOf({ step: "chatter", readyBack: "jrp" })).toBe("jrp");
    expect(routeOf({ step: "route", readyBack: "installation" })).toBe("element");
  });
  it("skips an installed alpha in both directions and after a refresh", () => {
    const experience: OnboardingState = { step: "experience", readyBack: "experience" };
    expect(transition(experience, "new", true).step).toBe("installation");
    expect(transition({ step: "installation", readyBack: "experience" }, "back", true).step).toBe(
      "experience",
    );
    expect(transition({ step: "installation", readyBack: "experience" }, "back", false).step).toBe(
      "alpha",
    );
    expect(transition({ step: "alpha", readyBack: "experience" }, "next", true).step).toBe(
      "installation",
    );
  });
  it("identifies recommendations by TUF slug instead of a display name", () => {
    expect(recommendations.element.slug).toBe("element");
    expect(recommendations.element.installedId).toBe("Element");
    expect(recommendations.jrp.slug).toBe("jrp");
  });
  it("lists the effect remover among more mods only when nothing else covers it", () => {
    expect(moreModsFor("element", false)).toContain("effects");
    expect(moreModsFor("element", true)).toEqual(["countdown", "calibration", "youtube"]);
    expect(moreModsFor("jrp", false)).toEqual(["countdown", "calibration", "youtube"]);
  });
});
