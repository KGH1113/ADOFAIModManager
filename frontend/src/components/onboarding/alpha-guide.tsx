import { useReducedMotion } from "motion/react";
import { useEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { useManager } from "@/app/manager-provider";
import propertiesImage from "@/assets/onboarding/steam-properties.png";
import updateImage from "@/assets/onboarding/steam-update.webp";
import versionsImage from "@/assets/onboarding/steam-versions.webp";
import {
  alphaAccessCode,
  alphaGuideSteps,
  type SteamScreen,
  sceneStep,
  spotlightView,
  steamScreens,
} from "@/models/onboarding/alpha-guide";
import { Button } from "@/shared/ui/button";
import { Icon } from "@/shared/ui/icon";
import { runOperation } from "@/state/operations/operations-store";

const screenImages: Record<SteamScreen, string> = {
  properties: propertiesImage,
  versions: versionsImage,
  library: updateImage,
};
const tourInterval = 5_000;

export function AlphaGuide({ next }: { next(): void }) {
  const { t } = useTranslation();
  const { game, locked } = useManager();
  const reduced = useReducedMotion();
  const [active, setActive] = useState(0);
  const [touring, setTouring] = useState(true);
  const [paused, setPaused] = useState(false);
  const list = useRef<HTMLOListElement>(null);
  const detected = !!game.data?.detected;
  const ready = detected && !!game.data?.alphaInstalled && !game.isError;
  const autoplay = touring && !reduced && !ready;
  const choose = (index: number) => {
    setTouring(false);
    setActive(index);
  };
  useEffect(() => {
    if (!autoplay) return;
    // The user has switched to Steam; keep the step they were reading.
    const stop = () => setTouring(false);
    window.addEventListener("blur", stop);
    return () => window.removeEventListener("blur", stop);
  }, [autoplay]);
  useEffect(() => {
    if (!autoplay || paused) return;
    const timer = window.setInterval(
      () => setActive((index) => (index + 1) % alphaGuideSteps.length),
      tourInterval,
    );
    return () => window.clearInterval(timer);
  }, [autoplay, paused]);
  useEffect(() => {
    // A short window can't fit every step once one opens; keep the open one in view
    // after its details finish expanding.
    const timer = window.setTimeout(() => {
      const steps = list.current;
      const item = steps?.children[active];
      if (!steps || !(item instanceof HTMLElement)) return;
      const top = item.offsetTop - steps.offsetTop;
      const bottom = top + item.offsetHeight;
      if (top < steps.scrollTop) steps.scrollTop = top;
      else if (bottom > steps.scrollTop + steps.clientHeight)
        steps.scrollTop = bottom - steps.clientHeight;
    }, 260);
    return () => window.clearTimeout(timer);
  }, [active]);
  return (
    <div className="alpha-guide">
      <div className="guide-heading">
        <span className="guide-eyebrow">{t("onboarding.alpha.eyebrow")}</span>
        <h1 id="onboarding-title" tabIndex={-1}>
          {t("onboarding.alpha.title")}
        </h1>
        <p>{t("onboarding.alpha.description")}</p>
      </div>
      <section
        className="alpha-guide-body"
        aria-label={t("onboarding.alpha.steps")}
        onPointerEnter={() => setPaused(true)}
        onPointerLeave={() => setPaused(false)}
        onFocus={() => setPaused(true)}
        onBlur={(event) => {
          if (!event.currentTarget.contains(event.relatedTarget)) setPaused(false);
        }}
      >
        <ol className="alpha-guide-steps" ref={list}>
          {alphaGuideSteps.map((step, index) => (
            <li key={step.key} data-active={active === index}>
              <button
                type="button"
                className="alpha-step"
                aria-current={active === index ? "step" : undefined}
                onClick={() => choose(index)}
              >
                <span className="alpha-step-number" aria-hidden="true">
                  {index + 1}
                </span>
                <span className="alpha-step-text">
                  <strong>{t(`onboarding.alpha.${step.key}.title`)}</strong>
                  <span>{t(`onboarding.alpha.${step.key}.description`)}</span>
                </span>
              </button>
              {step.key === "code" && (
                <div className="alpha-step-extra" inert={active !== index}>
                  <div>
                    <AccessCode />
                  </div>
                </div>
              )}
            </li>
          ))}
        </ol>
        <div className="alpha-stage">
          <figure className="alpha-spotlight">
            {(Object.keys(screenImages) as SteamScreen[]).map((screen) => (
              <SpotlightScene
                key={screen}
                screen={screen}
                step={sceneStep(screen, active)}
                shown={alphaGuideSteps[active].screen === screen}
              />
            ))}
          </figure>
        </div>
      </section>
      <div className="alpha-guide-footer">
        {detected ? (
          <p className="alpha-status" data-ready={ready} role="status">
            {ready ? (
              <Icon name="ready" size={16} />
            ) : (
              <Icon name="loading" size={16} className="animate-spin" />
            )}
            <span>
              <strong>
                {t(ready ? "onboarding.alpha.installed" : "onboarding.alpha.waiting")}
              </strong>
              {!ready && <span>{t("onboarding.alpha.waitingHint")}</span>}
            </span>
          </p>
        ) : (
          <div className="alpha-game-location">
            <p>{t("onboarding.game.chooseHint")}</p>
            <Button size="small" disabled={locked} onClick={() => void game.chooseGame()}>
              <Icon name="folder" size={16} />
              {t("onboarding.game.choose")}
            </Button>
            <Button
              variant="ghost"
              size="icon"
              disabled={locked || game.isFetching}
              aria-label={t("common.refresh")}
              onClick={() => void game.refresh()}
            >
              <Icon name="refresh" className={game.isFetching ? "animate-spin" : ""} />
            </Button>
          </div>
        )}
        {ready ? (
          <Button variant="primary" disabled={locked} onClick={next}>
            {t("onboarding.alpha.continue")}
            <Icon name="right" />
          </Button>
        ) : (
          <Button variant="primary" disabled={locked} onClick={next}>
            {t("onboarding.alpha.skip")}
            <Icon name="right" />
          </Button>
        )}
      </div>
    </div>
  );
}

function SpotlightScene({
  screen,
  step: index,
  shown,
}: {
  screen: SteamScreen;
  step: number;
  shown: boolean;
}) {
  const { t } = useTranslation();
  const step = alphaGuideSteps[index];
  const size = steamScreens[screen];
  const view = spotlightView(size, step.focus, step.target);
  return (
    <div
      className="alpha-spotlight-scene"
      data-screen={screen}
      data-shown={shown}
      aria-hidden={!shown}
    >
      <img
        className="alpha-spotlight-image"
        src={screenImages[screen]}
        alt={shown ? t(`onboarding.alpha.${step.key}.alt`) : ""}
        width={size.width}
        height={size.height}
        draggable={false}
        style={{
          transform: `translate(${view.image.x}%, ${view.image.y}%) scale(${view.image.scale})`,
        }}
      />
      <span
        className="alpha-spotlight-target"
        style={{
          left: `${view.target.left}%`,
          top: `${view.target.top}%`,
          width: `${view.target.width}%`,
          height: `${view.target.height}%`,
        }}
      />
    </div>
  );
}

function AccessCode() {
  const { t } = useTranslation();
  const [copied, setCopied] = useState(false);
  return (
    <div className="alpha-code">
      <code>{alphaAccessCode}</code>
      <Button
        variant="ghost"
        size="icon"
        aria-label={t(copied ? "setup.copied" : "onboarding.alpha.code.copy")}
        title={t(copied ? "setup.copied" : "onboarding.alpha.code.copy")}
        onBlur={() => setCopied(false)}
        onClick={() =>
          void runOperation("onboarding.alpha.code.copy", async () => {
            await navigator.clipboard.writeText(alphaAccessCode);
            setCopied(true);
          })
        }
      >
        <Icon name={copied ? "check" : "copy"} size={16} />
      </Button>
    </div>
  );
}
