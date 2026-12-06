import { useTranslation } from "react-i18next";
import { useManager } from "@/app/manager-provider";
import type { useRecommendations } from "@/hooks/mods/use-recommendations";
import {
  type OnboardingRoute,
  type RecommendationKey,
  recommendations,
  routeMods,
} from "@/models/onboarding/onboarding-model";
import { Progress } from "@/sections/onboarding/recommendation-step";
import { Button } from "@/shared/ui/button";
import { Icon } from "@/shared/ui/icon";
import "./route-step.css";

type Flow = ReturnType<typeof useRecommendations>;

function RouteCard({
  route,
  flow,
  choose,
}: {
  route: Exclude<OnboardingRoute, "skip">;
  flow: Flow;
  choose(route: OnboardingRoute): void;
}) {
  const { t } = useTranslation();
  const { game, locked } = useManager();
  const mods = routeMods[route];
  const installed = (key: RecommendationKey) =>
    !!game.data?.mods.some(
      (mod) =>
        mod.installed && mod.id.toLowerCase() === recommendations[key].installedId.toLowerCase(),
    );
  const ready = mods.every(installed) && !mods.some((key) => key === flow.failed);
  const retry = mods.some((key) => key === flow.failed);
  // Element ships for Windows and macOS only.
  const unsupported = route === "element" && game.runtime?.platform === "linux" && !ready;
  const recommended = route === "element" && !unsupported;
  const busy = !!flow.active && mods.some((key) => key === flow.active?.key);
  return (
    <section className="route-option" aria-labelledby={`route-${route}-title`}>
      <header className="route-option-title">
        <h2 id={`route-${route}-title`}>{t(`onboarding.route.${route}`)}</h2>
        {recommended && <span className="route-badge">{t("onboarding.route.recommended")}</span>}
      </header>
      <ul className="route-mods" aria-label={t(`onboarding.route.mods.${route}`)}>
        {mods.map((key) => (
          <li key={key}>{recommendations[key].name}</li>
        ))}
      </ul>
      <p className="route-count">{t(`onboarding.route.mods.${route}`)}</p>
      <Button
        className="route-install"
        variant={recommended ? "primary" : "secondary"}
        disabled={unsupported || locked || !game.data?.installed || !!game.data?.gameRunning}
        pending={busy}
        onClick={async () => {
          if (ready || (await flow.installAll(mods))) choose(route);
        }}
        data-testid={`route-${route}`}
      >
        {!busy && !unsupported && <Icon name={ready ? "right" : "download"} size={16} />}
        {t(
          unsupported
            ? "onboarding.element.unsupported"
            : ready
              ? "onboarding.continue"
              : retry
                ? "onboarding.retry"
                : "common.install",
        )}
      </Button>
    </section>
  );
}

/** Element alone or JRP with separate mods. Installing one opens its introductions. */
export function RouteStep({ flow, choose }: { flow: Flow; choose(route: OnboardingRoute): void }) {
  const { t } = useTranslation();
  const { locked } = useManager();
  return (
    <div className="route-step">
      <header className="route-heading">
        <h1 id="onboarding-title" tabIndex={-1}>
          {t("onboarding.route.title")}
        </h1>
        <p>{t("onboarding.route.subtitle")}</p>
      </header>
      <div className="route-options">
        <RouteCard route="element" flow={flow} choose={choose} />
        <RouteCard route="jrp" flow={flow} choose={choose} />
      </div>
      <Progress flow={flow} />
      <div className="route-skip">
        <Button variant="ghost" disabled={locked} onClick={() => choose("skip")}>
          {t("onboarding.skip")}
          <Icon name="right" />
        </Button>
      </div>
    </div>
  );
}
