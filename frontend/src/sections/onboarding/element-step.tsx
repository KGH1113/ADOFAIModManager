import { useTranslation } from "react-i18next";
import { useManager } from "@/app/manager-provider";
import type { useRecommendations } from "@/hooks/mods/use-recommendations";
import { ElementIntro } from "@/sections/onboarding/element-intro";
import { InstallButton, Progress } from "@/sections/onboarding/recommendation-step";
import { Button } from "@/shared/ui/button";
import { Icon } from "@/shared/ui/icon";

export function ElementStep({
  flow,
  next,
}: {
  flow: ReturnType<typeof useRecommendations>;
  next(): void;
}) {
  const { t } = useTranslation();
  const { game, locked } = useManager();
  const installed = game.data?.mods.find(
    (mod) => mod.installed && mod.id.toLowerCase() === "element",
  );
  const shouldContinue = !!installed || game.runtime?.platform === "linux";
  return (
    <ElementIntro
      disabled={!!installed && !installed.enabled}
      status={<Progress flow={flow} />}
      actions={
        <>
          <InstallButton modKey="element" flow={flow} />
          <Button variant={shouldContinue ? "primary" : "ghost"} disabled={locked} onClick={next}>
            {t(shouldContinue ? "onboarding.continue" : "onboarding.skip")}
            <Icon name="right" />
          </Button>
        </>
      }
    />
  );
}
