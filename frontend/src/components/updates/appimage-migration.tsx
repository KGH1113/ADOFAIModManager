import { useState } from "react";
import { useTranslation } from "react-i18next";
import { useApi } from "@/api/app-api-provider";
import { useManager } from "@/app/manager-provider";
import { Button } from "@/shared/ui/button";
import { Dialog } from "@/shared/ui/dialog";
import { runOperation } from "@/state/operations/operations-store";

// The AppImage updater cannot switch an install to deb or rpm, so this release
// asks AppImage users to reinstall. Keep in sync with scripts/prepare-update-release.mjs.
export const LAST_APPIMAGE_VERSION = "0.2.6";
export const DOWNLOAD_PAGE = "https://github.com/KGH1113/ADOFAIModManager/releases/latest";

function useAppImage() {
  const api = useApi();
  const { game } = useManager();
  const runtime = game.runtime;
  return {
    active: runtime?.bundle === "appimage",
    linuxPackage: runtime?.linuxPackage ?? null,
    open: () => {
      void runOperation("migration.open", () => api.desktop.openUrl(DOWNLOAD_PAGE));
    },
  };
}

/** Shown on every launch of the AppImage until the user reinstalls. */
export function AppImageMigration() {
  const { t } = useTranslation();
  const appImage = useAppImage();
  const [dismissed, setDismissed] = useState(false);
  if (!appImage.active) return null;
  return (
    <Dialog
      open={!dismissed}
      onOpenChange={(open) => {
        if (!open) setDismissed(true);
      }}
      title={t("migration.title")}
      description={t("migration.description", { version: LAST_APPIMAGE_VERSION })}
    >
      <ol className="migration-steps">
        <li>
          {t(
            appImage.linuxPackage
              ? `migration.download.${appImage.linuxPackage}`
              : "migration.download",
          )}
        </li>
        <li>{t("migration.remove")}</li>
      </ol>
      <div className="dialog-actions">
        <Button onClick={() => setDismissed(true)}>{t("migration.later")}</Button>
        <Button variant="primary" onClick={appImage.open}>
          {t("migration.open")}
        </Button>
      </div>
    </Dialog>
  );
}

/** Explains in settings why an AppImage stops receiving updates. */
export function AppImageNotice() {
  const { t } = useTranslation();
  const appImage = useAppImage();
  if (!appImage.active) return null;
  return (
    <div className="migration-notice">
      <p>{t("migration.settings", { version: LAST_APPIMAGE_VERSION })}</p>
      <Button size="small" onClick={appImage.open}>
        {t("migration.open")}
      </Button>
    </div>
  );
}
