import { useTranslation } from "react-i18next";
import { useManager } from "@/app/manager-provider";
import {
  type OnboardingRoute,
  type RecommendationKey,
  recommendations,
} from "@/models/onboarding/onboarding-model";
import { Icon, type IconName } from "@/shared/ui/icon";
import "./route-step.css";

/** What a player gets from either route, one row each, in the order of the JRP route's pages. */
const features: { key: string; icon: IconName; mod: RecommendationKey }[] = [
  { key: "display", icon: "layout", mod: "jrp" },
  { key: "chatter", icon: "sliders", mod: "chatter" },
  { key: "effects", icon: "eye", mod: "effects" },
];

/** Element alone or JRP with separate mods: one comparison, the recommended route first. */
export function RouteStep({ choose }: { choose(route: OnboardingRoute): void }) {
  const { t } = useTranslation();
  const { game, locked } = useManager();
  // Element ships for Windows and macOS only; Linux players go the JRP way.
  const elementAvailable = game.runtime?.platform !== "linux";
  return (
    <div className="route-step">
      <header className="route-heading">
        <p className="route-eyebrow">
          <Icon name="check" size={15} />
          {t("onboarding.route.eyebrow")}
        </p>
        <h1 id="onboarding-title" tabIndex={-1}>
          {t("onboarding.route.title")}
        </h1>
        <p className="route-subtitle">{t("onboarding.route.subtitle")}</p>
      </header>
      <div className="route-compare">
        <ul className="route-features" aria-label={t("onboarding.route.features")}>
          {features.map((feature) => (
            <li key={feature.key}>
              <Icon name={feature.icon} size={18} />
              {t(`onboarding.route.feature.${feature.key}`)}
            </li>
          ))}
        </ul>
        <button
          type="button"
          className="route-option route-element"
          data-recommended={elementAvailable}
          disabled={locked || !elementAvailable}
          onClick={() => choose("element")}
          data-testid="route-element"
        >
          <span className="route-option-title">
            {t("onboarding.route.element")}
            {elementAvailable && (
              <span className="route-badge">{t("onboarding.route.recommended")}</span>
            )}
          </span>
          <span className="route-mods">
            <span className="route-mod route-mod-whole">{recommendations.element.name}</span>
          </span>
          <span className="route-action">
            {elementAvailable ? t("onboarding.route.start") : t("onboarding.element.unsupported")}
            {elementAvailable && <Icon name="right" size={17} />}
          </span>
        </button>
        <button
          type="button"
          className="route-option route-jrp"
          disabled={locked}
          onClick={() => choose("jrp")}
          data-testid="route-jrp"
        >
          <span className="route-option-title">{t("onboarding.route.jrp")}</span>
          <span className="route-mods">
            {features.map((feature) => (
              <span key={feature.key} className="route-mod">
                {recommendations[feature.mod].name}
              </span>
            ))}
          </span>
          <span className="route-action">
            {t("onboarding.route.start")}
            <Icon name="right" size={17} />
          </span>
        </button>
      </div>
    </div>
  );
}
