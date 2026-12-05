import { lazy, Suspense, useState } from "react";
import { useTranslation } from "react-i18next";
import { useManager } from "@/app/manager-provider";
import type { useRecommendations } from "@/hooks/mods/use-recommendations";
import { ElementIntro } from "@/sections/onboarding/element-intro";
import { InstallButton, Progress } from "@/sections/onboarding/recommendation-step";
import { Button } from "@/shared/ui/button";
import { Icon } from "@/shared/ui/icon";
import "./element-step.css";

const topics = ["viewer", "keys", "overlay", "effects"] as const;
const PreviewMedia = import.meta.env.DEV
  ? lazy(async () => ({
      default: (await import("@/components/onboarding/element-guide-preview")).ElementFeatureMedia,
    }))
  : null;
const Studio = import.meta.env.DEV
  ? lazy(async () => ({ default: (await import("./element-showcase")).ElementShowcase }))
  : null;

export function ElementStep({
  flow,
  next,
}: {
  flow: ReturnType<typeof useRecommendations>;
  next(): void;
}) {
  const { t } = useTranslation();
  const { game, locked } = useManager();
  const [topic, setTopic] = useState<(typeof topics)[number]>("viewer");
  const params = import.meta.env.DEV ? new URLSearchParams(window.location.search) : null;
  const concept = params?.get("preview") === "1" ? params.get("element") : null;
  const quick = concept === "quick";
  const guide = concept === "guide";
  const installed = game.data?.mods.find(
    (mod) => mod.installed && mod.id.toLowerCase() === "element",
  );
  const shortcut = (
    <span className="element-key-combo">
      <kbd>{t("onboarding.element.leftCtrl")}</kbd> + <kbd>F9</kbd>
    </span>
  );

  const shouldContinue = !!installed || game.runtime?.platform === "linux";
  const actions = (
    <>
      <InstallButton modKey="element" flow={flow} />
      <Button variant={shouldContinue ? "primary" : "ghost"} disabled={locked} onClick={next}>
        {t(shouldContinue ? "onboarding.continue" : "onboarding.skip")}
        <Icon name="right" />
      </Button>
    </>
  );
  if (Studio && concept === "studio") {
    return (
      <Suspense fallback={null}>
        <Studio actions={actions} status={<Progress flow={flow} />} shortcut={shortcut} />
      </Suspense>
    );
  }
  if (!quick && !guide && concept !== "explore") {
    return (
      <ElementIntro
        key={installed ? (installed.enabled ? "enabled" : "disabled") : "absent"}
        platform={game.runtime?.platform}
        actions={actions}
        status={<Progress flow={flow} />}
        installation={installed ? (installed.enabled ? "enabled" : "disabled") : "absent"}
        shortcut={shortcut}
      />
    );
  }
  return (
    <section aria-labelledby="onboarding-title" className="element-step-scroll">
      <div className={quick ? "welcome-scene element-quick" : "recommendation-step element-step"}>
        <div className="recommendation-sidebar">
          <div className="recommendation-heading">
            <div>
              <h1 id="onboarding-title" tabIndex={-1}>
                Element
              </h1>
              <p>{t(guide ? "onboarding.element.guideIntro" : "onboarding.element.intro")}</p>
            </div>
          </div>
          {guide ? (
            <ol className="element-instructions">
              <li>
                {shortcut}
                <span>{t("onboarding.element.guideOpen")}</span>
              </li>
              <li>{t("onboarding.element.guideAdd")}</li>
              <li>{t("onboarding.element.guideSave")}</li>
            </ol>
          ) : (
            <div className="element-shortcut">
              <span>{t("onboarding.element.shortcut")}</span>
              {shortcut}
            </div>
          )}
          <Progress flow={flow} />
          <footer className="recommendation-actions">
            <div>{actions}</div>
          </footer>
        </div>
        {!quick && (
          <div className="element-feature-stage">
            {!guide && (
              <fieldset className="element-topics" aria-label={t("onboarding.element.features")}>
                {topics.map((key) => (
                  <button
                    type="button"
                    key={key}
                    aria-pressed={topic === key}
                    aria-controls="element-recording"
                    onClick={() => setTopic(key)}
                  >
                    {t(`onboarding.element.${key}`)}
                  </button>
                ))}
              </fieldset>
            )}
            <figure id="element-recording">
              {PreviewMedia && (
                <Suspense fallback={null}>
                  <PreviewMedia key={topic} feature={guide ? "viewer" : topic} />
                </Suspense>
              )}
              <figcaption>
                {t(guide ? "onboarding.element.viewerResult" : `onboarding.element.${topic}Hint`)}
              </figcaption>
            </figure>
          </div>
        )}
      </div>
    </section>
  );
}
