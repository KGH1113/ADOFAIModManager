import { useState } from "react";
import { useTranslation } from "react-i18next";
import { useManager } from "@/app/manager-provider";
import { describeUmmUpdate, type Installation } from "@/models/installation/installation-model";
import { Button } from "@/shared/ui/button";
import { Dialog } from "@/shared/ui/dialog";
import { Icon } from "@/shared/ui/icon";
import { usePreferences } from "@/state/preferences/preferences-store";

/**
 * Asks on every launch until the game's UMM matches the bundled payload. Earlier app
 * versions installed UMM 0.32.5 with Harmony 2.3.6, which mods built for Harmony 2.4
 * cannot run on. Welcome handles the same case on its installation step.
 */
export function UmmUpdatePrompt() {
  const { t } = useTranslation();
  const { game, busy, locked } = useManager();
  const welcomeOpen = usePreferences((state) => state.welcomeOpen);
  const [dismissed, setDismissed] = useState(false);
  const installation = game.data;
  if (welcomeOpen || !installation?.updateAvailable) return null;
  return (
    <Dialog
      open={!dismissed}
      onOpenChange={(open) => {
        if (!open) setDismissed(true);
      }}
      title={t("umm.update.title")}
      description={t("umm.update.description")}
      locked={busy}
    >
      <p className="umm-update-versions">UMM {describeUmmUpdate(installation)}</p>
      {installation.gameRunning && <p className="inline-warning">{t("umm.update.gameRunning")}</p>}
      <div className="dialog-actions">
        <Button onClick={() => setDismissed(true)} disabled={busy}>
          {t("umm.update.later")}
        </Button>
        {/* The engine checks for a running game itself, so a game closed after the last
            status refresh does not keep this button disabled. */}
        <Button
          variant="primary"
          pending={busy}
          disabled={locked}
          onClick={() => {
            void game.execute("update");
          }}
        >
          {t("umm.update.now")}
        </Button>
      </div>
    </Dialog>
  );
}

export function UmmUpdateNotice({ installation }: { installation?: Installation }) {
  const { t } = useTranslation();
  if (!installation?.updateAvailable) return null;
  return (
    <p className="inline-warning" role="status">
      <Icon name="alert" size={16} />
      {t("umm.update.notice", { versions: describeUmmUpdate(installation) })}
    </p>
  );
}
