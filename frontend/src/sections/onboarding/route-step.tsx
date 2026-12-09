import { useTranslation } from "react-i18next";
import { useApi } from "@/api/app-api-provider";
import { useManager } from "@/app/manager-provider";
import hero from "@/assets/onboarding/element/route-hero.webp";
import type { useRecommendations } from "@/hooks/mods/use-recommendations";
import { seedElementNote } from "@/models/onboarding/element-note-keys";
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
type InstallRoute = Exclude<OnboardingRoute, "skip">;

/** Installs every mod of a route, or continues when they are all there already. */
function RouteButton({
  route,
  label,
  flow,
  choose,
}: {
  route: InstallRoute;
  label: string;
  flow: Flow;
  choose(route: OnboardingRoute): void;
}) {
  const { t } = useTranslation();
  const api = useApi();
  const { game, locked } = useManager();
  const mods = routeMods[route];
  const installed = (key: RecommendationKey) =>
    !!game.data?.mods.some(
      (mod) =>
        mod.installed && mod.id.toLowerCase() === recommendations[key].installedId.toLowerCase(),
    );
  const retry = mods.some((key) => key === flow.failed);
  const ready = mods.every(installed) && !retry;
  // Element ships for Windows and macOS only.
  const unsupported = route === "element" && game.runtime?.platform === "linux" && !ready;
  const busy = !!flow.active && mods.some((key) => key === flow.active?.key);
  return (
    <Button
      variant={route === "element" && !unsupported ? "primary" : "secondary"}
      disabled={unsupported || locked || !game.data?.installed || !!game.data?.gameRunning}
      pending={busy}
      onClick={async () => {
        if (!ready && !(await flow.installAll(mods))) return;
        // A first ElementNote starts on 10K hands and no foot keys; the key page can change the hands.
        if (route === "element") await seedElementNote(api.elementNote).catch(() => {});
        choose(route);
      }}
      data-testid={`route-${route}`}
    >
      {!busy && !unsupported && <Icon name={ready ? "right" : "download"} size={16} />}
      {unsupported
        ? t("onboarding.element.unsupported")
        : ready
          ? t("onboarding.continue")
          : retry
            ? t("onboarding.retry")
            : label}
    </Button>
  );
}

/** The all-in-one way leads and installs Element; the JRP way is one row under it that leads on. */
export function RouteStep({ flow, choose }: { flow: Flow; choose(route: OnboardingRoute): void }) {
  const { t } = useTranslation();
  const { locked } = useManager();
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
          <RouteButton
            route="element"
            label={t("onboarding.route.element.install")}
            flow={flow}
            choose={choose}
          />
        </div>
      </section>
      <section className="route-alternative" aria-labelledby="route-jrp-title">
        <div>
          <h2 id="route-jrp-title">{t("onboarding.route.jrp")}</h2>
          <p>{routeMods.jrp.map((key) => recommendations[key].name).join(" · ")}</p>
        </div>
        {/* Only leads on: each page of the JRP route installs or skips its own mod. */}
        <Button
          size="icon"
          className="route-next"
          disabled={locked}
          aria-labelledby="route-jrp-title"
          onClick={() => choose("jrp")}
          data-testid="route-jrp"
        >
          <Icon name="right" size={18} />
        </Button>
      </section>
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
