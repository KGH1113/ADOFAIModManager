import { AnimatePresence } from "motion/react";
import { useState } from "react";
import { useTranslation } from "react-i18next";
import { useManager } from "@/app/manager-provider";
import { UmmUpdateButton } from "@/components/installation/umm-update";
import { AlphaGuide } from "@/components/onboarding/alpha-guide";
import { CinematicScene } from "@/components/onboarding/cinematic-scene";
import { ElementNoteKeysStep } from "@/components/onboarding/element-note-keys-step";
import { ExperienceScene } from "@/components/onboarding/experience-scene";
import { JrpKeysStep } from "@/components/onboarding/jrp-keys-step";
import { ModSettingsGuide } from "@/components/onboarding/setup-guides";
import { StagedScene } from "@/components/onboarding/staged-scene";
import { TufIntro } from "@/components/onboarding/tuf-intro";
import { WelcomeScene } from "@/components/onboarding/welcome-scene";
import { LanguageMenu } from "@/components/settings/language-menu";
import { useRecommendations } from "@/hooks/mods/use-recommendations";
import { needsLaunchOption } from "@/models/installation/launch-option";
import { type OnboardingEvent, routeOf, setupSteps } from "@/models/onboarding/onboarding-model";
import { ElementStep } from "@/sections/onboarding/element-step";
import { InstallationStep, ReadyLaunchNote } from "@/sections/onboarding/installation-step";
import {
  MoreModsStep,
  RecommendationStep,
  TufStep,
} from "@/sections/onboarding/recommendation-step";
import { RouteStep } from "@/sections/onboarding/route-step";
import { Button } from "@/shared/ui/button";
import { Icon } from "@/shared/ui/icon";
import { usePreferences } from "@/state/preferences/preferences-store";

export function OnboardingPage() {
  const { t } = useTranslation();
  const { game, locked } = useManager();
  const onboarding = usePreferences((state) => state.onboarding);
  const { step } = onboarding;
  const route = routeOf(onboarding);
  const alphaInstalled = !!game.data?.alphaInstalled;
  const jrpInstalled = !!game.data?.mods.some(
    (mod) => mod.installed && mod.id.toLowerCase() === "jipperresourcepack",
  );
  const sequence = setupSteps(alphaInstalled && step !== "alpha", jrpInstalled, route);
  const recommendations = useRecommendations();
  const [navigation, setNavigation] = useState({ step, direction: 1 });
  if (navigation.step !== step)
    setNavigation({
      step,
      direction: sequence.indexOf(step) > sequence.indexOf(navigation.step) ? 1 : -1,
    });
  const dispatch = usePreferences((state) => state.send);
  const send = (event: OnboardingEvent) => dispatch(event, alphaInstalled, jrpInstalled);
  const complete = usePreferences((state) => state.complete);
  const progress = sequence.indexOf(step);
  // Someone who has used mods before, or set up later, can still have an old UMM. The last step
  // says so in its one line and offers the update beside Get Started.
  const installation = game.data;
  const outdated =
    !!installation?.installed &&
    installation.updateAvailable &&
    !(installation.assemblyPatchKept && needsLaunchOption(installation.launch));
  return (
    <div className="onboarding">
      <header className="onboarding-header">
        <LanguageMenu />
      </header>
      <div className="onboarding-stage">
        <AnimatePresence initial={false} custom={navigation.direction}>
          <CinematicScene key={step} step={step}>
            {step === "welcome" && (
              <WelcomeScene locked={locked} onContinue={() => send("continue")} />
            )}
            {step === "experience" && (
              <ExperienceScene select={(returning) => send(returning ? "returning" : "new")} />
            )}
            {step === "alpha" && <AlphaGuide next={() => send("next")} />}
            {step === "installation" && <InstallationStep next={() => send("next")} />}
            {step === "route" && <RouteStep choose={(choice) => send(`route:${choice}`)} />}
            {step === "element" && <ElementStep flow={recommendations} next={() => send("next")} />}
            {step === "elementKeys" && <ElementNoteKeysStep next={() => send("next")} />}
            {step === "modSettings" && <ModSettingsGuide next={() => send("next")} />}
            {step === "keyBindings" && <JrpKeysStep next={() => send("next")} />}
            {(step === "jrp" || step === "chatter" || step === "effects") && (
              <RecommendationStep
                key={step}
                kind={step}
                flow={recommendations}
                next={() => send("next")}
              />
            )}
            {step === "tufIntro" && <TufIntro next={() => send("next")} disabled={locked} />}
            {step === "tuf" && <TufStep flow={recommendations} next={() => send("next")} />}
            {step === "more" && (
              <MoreModsStep route={route} flow={recommendations} next={() => send("next")} />
            )}
            {step === "ready" && (
              <StagedScene kind="ready">
                <div className="ready-scene">
                  <div className="ready-mark">
                    <Icon name="ready" size={32} />
                  </div>
                  <h1 id="onboarding-title" tabIndex={-1}>
                    {t("onboarding.ready.title")}
                  </h1>
                  <p className="scene-description" aria-live="polite">
                    {t(outdated ? "onboarding.install.outdated" : "onboarding.ready.returning")}
                  </p>
                  <ReadyLaunchNote />
                  <div className="ready-actions">
                    {outdated && <UmmUpdateButton />}
                    <Button
                      variant={outdated ? "secondary" : "primary"}
                      disabled={locked}
                      onClick={() => complete(!!game.data?.installed)}
                      data-testid="get-started"
                    >
                      {t("onboarding.getStarted")}
                      <Icon name="right" />
                    </Button>
                  </div>
                </div>
              </StagedScene>
            )}
          </CinematicScene>
        </AnimatePresence>
      </div>
      <footer className="onboarding-footer">
        <div>
          {step !== "welcome" && step !== "experience" && (
            <Button variant="ghost" size="small" disabled={locked} onClick={() => send("back")}>
              <Icon name="left" size={15} />
              {t("onboarding.back")}
            </Button>
          )}
          {step === "tufIntro" && (
            <Button variant="ghost" size="small" disabled={locked} onClick={() => send("next")}>
              {t("onboarding.skip")}
            </Button>
          )}
          {step === "installation" && (
            <Button variant="ghost" size="small" disabled={locked} onClick={() => send("defer")}>
              {t("onboarding.later")}
            </Button>
          )}
        </div>
        <div
          className="step-indicators"
          role="progressbar"
          aria-label={t("onboarding.step.setup")}
          aria-valuemin={0}
          aria-valuemax={sequence.length - 1}
          aria-valuenow={progress}
        >
          {sequence.map((name, index) => (
            <span key={name} className={progress === index ? "active" : ""} />
          ))}
        </div>
      </footer>
    </div>
  );
}
