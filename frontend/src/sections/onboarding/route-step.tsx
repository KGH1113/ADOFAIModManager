import { useTranslation } from "react-i18next";
import { useManager } from "@/app/manager-provider";
import hero from "@/assets/onboarding/element/route-hero.webp";
import {
  type OnboardingRoute,
  recommendations,
  routeMods,
} from "@/models/onboarding/onboarding-model";
import { Button } from "@/shared/ui/button";
import { Icon } from "@/shared/ui/icon";
import "./route-step.css";

/**
 * The all-in-one way leads; the JRP way is one row under it. Both only lead on: the
 * Element introduction installs Element, and each JRP page installs or skips its own mod.
 */
export function RouteStep({ choose }: { choose(route: OnboardingRoute): void }) {
  const { t } = useTranslation();
  const { game, locked } = useManager();
  const elementInstalled = !!game.data?.mods.some(
    (mod) => mod.installed && mod.id.toLowerCase() === "element",
  );
  // Element ships for Windows and macOS only.
  const unsupported = game.runtime?.platform === "linux" && !elementInstalled;
  return (
    <div className="route-step">
      <h1 id="onboarding-title" tabIndex={-1}>
        {t("onboarding.route.title")}
      </h1>
      <section className="route-hero" aria-labelledby="route-element-title">
        <img src={hero} alt={t("onboarding.route.element.alt")} />
        <div className="route-hero-copy">
          <h2 id="route-element-title">
            {t("onboarding.route.element")}
            <span className="route-badge">{t("onboarding.route.recommended")}</span>
          </h2>
          <p>{t("onboarding.route.element.description")}</p>
          <Button
            className="route-next"
            variant={unsupported ? "secondary" : "primary"}
            disabled={unsupported || locked}
            onClick={() => choose("element")}
            data-testid="route-element"
          >
            {unsupported ? t("onboarding.element.unsupported") : t("onboarding.route.element.next")}
            {!unsupported && <Icon name="right" />}
          </Button>
        </div>
      </section>
      <section className="route-alternative" aria-labelledby="route-jrp-title">
        <div>
          <h2 id="route-jrp-title">{t("onboarding.route.jrp")}</h2>
          <p>{routeMods.jrp.map((key) => recommendations[key].name).join(" · ")}</p>
        </div>
        <Button
          variant="ghost"
          size="icon"
          className="route-next route-row-link"
          disabled={locked}
          aria-labelledby="route-jrp-title"
          onClick={() => choose("jrp")}
          data-testid="route-jrp"
        >
          <Icon name="right" size={18} />
        </Button>
      </section>
      <div className="route-skip">
        <Button variant="ghost" disabled={locked} onClick={() => choose("skip")}>
          {t("onboarding.skip")}
          <Icon name="right" />
        </Button>
      </div>
    </div>
  );
}
