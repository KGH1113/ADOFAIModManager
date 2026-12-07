import { useTranslation } from "react-i18next";
import { useManager } from "@/app/manager-provider";
import { ElementIntro } from "@/sections/onboarding/element-intro";
import { Button } from "@/shared/ui/button";
import { Icon } from "@/shared/ui/icon";

/** Introduces Element after the route page installed it. */
export function ElementStep({ next }: { next(): void }) {
  const { t } = useTranslation();
  const { game, locked } = useManager();
  const installed = game.data?.mods.find(
    (mod) => mod.installed && mod.id.toLowerCase() === "element",
  );
  return (
    <ElementIntro
      disabled={!!installed && !installed.enabled}
      action={
        <Button variant="primary" disabled={locked} onClick={next}>
          {t("onboarding.continue")}
          <Icon name="right" />
        </Button>
      }
    />
  );
}
