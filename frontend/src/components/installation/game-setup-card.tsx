import { useTranslation } from "react-i18next";
import type { Installation } from "@/models/installation/installation-model";
import { shortVersion } from "@/models/installation/umm-update-failure";
import { Button } from "@/shared/ui/button";
import { Icon } from "@/shared/ui/icon";
export function GameSetupCard({
  installation,
  busy,
  loading,
  choose,
  refresh,
  compact = false,
}: {
  installation?: Installation;
  busy: boolean;
  loading: boolean;
  choose(): void;
  refresh(): void;
  compact?: boolean;
}) {
  const { t } = useTranslation();
  // An installed UMM older than the bundled one: the card asks for the update instead.
  const outdated = !!installation?.installed && installation.updateAvailable;
  const summary = !installation?.installed
    ? t("install.notInstalled")
    : [
        t("onboarding.mods.installed"),
        shortVersion(installation.version),
        installation.injection !== "none" ? t(`install.method.${installation.injection}`) : null,
      ]
        .filter((part) => !!part)
        .join(" · ");
  return (
    <section
      className={`setup-card ${compact ? "setup-card-compact" : ""}`}
      aria-label={t("install.status")}
    >
      <div className="setup-card-heading">
        <span>
          {outdated ? (
            <Icon name="updateAvailable" size={16} className="text-warning" />
          ) : (
            <Icon name="ready" size={16} />
          )}
          {t("install.status")}
        </span>
        <Button
          variant="ghost"
          size="icon"
          onClick={refresh}
          disabled={busy || loading}
          aria-label={t("common.refresh")}
        >
          <Icon name="refresh" size={16} className={loading ? "animate-spin" : ""} />
        </Button>
      </div>
      {!compact && (
        <div className="setup-overview">
          <div>
            <h2>
              {t(
                outdated
                  ? "umm.update.outdatedTitle"
                  : installation?.installed
                    ? "manager.connected.title"
                    : "manager.connect.title",
              )}
            </h2>
            <p>
              {t(
                outdated
                  ? "umm.update.outdatedSubtitle"
                  : installation?.installed
                    ? "manager.connected.subtitle"
                    : "manager.connect.subtitle",
              )}
            </p>
          </div>
        </div>
      )}
      <div className="setup-detail">
        <div className="setup-row">
          <span className="setup-row-icon">
            <Icon name="folder" size={25} />
          </span>
          <div className="min-w-0 flex-1">
            <strong>{t("얼불춤")}</strong>
            <p className="truncate" title={installation?.gamePath ?? undefined}>
              {loading
                ? t("common.loading")
                : installation?.detected
                  ? installation.gamePath
                  : t("onboarding.game.missing")}
            </p>
          </div>
          <Button size="small" onClick={choose} disabled={busy}>
            <Icon name="folder" size={16} />
            {t(installation?.detected ? "setup.changeFolder" : "onboarding.game.choose")}
          </Button>
        </div>
        <div className="setup-row">
          <span
            className={`setup-row-icon ${
              outdated ? "text-warning" : installation?.installed ? "text-success" : ""
            }`}
          >
            <Icon name="puzzle" size={25} />
          </span>
          <div>
            <strong>Unity Mod Manager</strong>
            <p>
              {summary}
              {outdated && installation?.bundledVersion && (
                <span className="text-brand-text">
                  {" · "}
                  {t("umm.update.newVersion", {
                    version: shortVersion(installation.bundledVersion),
                  })}
                </span>
              )}
            </p>
          </div>
        </div>
      </div>
      {installation?.injection === "both" && (
        <p className="inline-warning" role="alert">
          <Icon name="alert" size={16} />
          {t("install.bothMethods")}
        </p>
      )}
      {installation?.gameRunning && (
        <p className="inline-warning">
          <Icon name="alert" size={16} />
          {t("onboarding.umm.quitGame")}
        </p>
      )}
      {installation?.warning && <p className="inline-warning">{installation.warning}</p>}
    </section>
  );
}
