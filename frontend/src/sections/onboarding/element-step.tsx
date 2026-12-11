import { useTranslation } from "react-i18next";
import { useApi } from "@/api/app-api-provider";
import { useManager } from "@/app/manager-provider";
import type { useRecommendations } from "@/hooks/mods/use-recommendations";
import { seedElementNote } from "@/models/onboarding/element-note-keys";
import { ElementIntro } from "@/sections/onboarding/element-intro";
import { Progress } from "@/sections/onboarding/recommendation-step";
import { Button } from "@/shared/ui/button";
import { Icon } from "@/shared/ui/icon";

/** Introduces Element, and installs it on the way to its key page. */
export function ElementStep({
  flow,
  next,
}: {
  flow: ReturnType<typeof useRecommendations>;
  next(): void;
}) {
  const { t } = useTranslation();
  const api = useApi();
  const { game, locked } = useManager();
  const installed = game.data?.mods.find(
    (mod) => mod.installed && mod.id.toLowerCase() === "element",
  );
  const retry = flow.failed === "element";
  const ready = !!installed && !retry;
  // Element ships for Windows and macOS only.
  const unsupported = !ready && game.runtime?.platform === "linux";
  const busy = flow.active?.key === "element";
  return (
    <ElementIntro
      disabled={!!installed && !installed.enabled}
      status={<Progress flow={flow} />}
      action={
        <Button
          className="element-install-action"
          variant="primary"
          disabled={
            unsupported || locked || (!ready && (!game.data?.installed || !!game.data.gameRunning))
          }
          pending={busy}
          onClick={async () => {
            if (!ready && !(await flow.install("element"))) return;
            // A first ElementNote starts on 10K hands and no foot keys; the key page can change the hands.
            await seedElementNote(api.elementNote).catch(() => {});
            next();
          }}
          data-testid="element-continue"
        >
          {!busy && !ready && !unsupported && <Icon name="download" size={16} />}
          {unsupported
            ? t("onboarding.element.unsupported")
            : ready
              ? t("onboarding.continue")
              : retry
                ? t("onboarding.retry")
                : t("onboarding.element.installAndContinue")}
          {ready && <Icon name="right" />}
        </Button>
      }
    />
  );
}
