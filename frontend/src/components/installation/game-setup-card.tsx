import { useTranslation } from "react-i18next";
import type { Installation } from "@/models/installation/installation-model";
import {
  canWriteLaunchOption,
  type LaunchInfo,
  needsLaunchOption,
} from "@/models/installation/launch-option";
import { shortVersion } from "@/models/installation/umm-update-failure";
import { Button } from "@/shared/ui/button";
import { Icon } from "@/shared/ui/icon";
import { type LaunchStep, useUmmUpdateStore } from "@/state/installation/umm-update-store";

/** The heading and subtitle keys for the card, in order of what matters most right now. */
function overviewKeys(
  installation: Installation | undefined,
  outdated: boolean,
  platformDone: boolean,
) {
  const launch = installation?.launch;
  if (platformDone) return ["launch.done.title", "launch.done.subtitle"] as const;
  if (installation?.installed && installation.assemblyPatchKept && needsLaunchOption(launch))
    return ["launch.kept.title", "launch.kept.subtitle"] as const;
  if (outdated)
    return [
      "umm.update.outdatedTitle",
      installation?.injection === "assembly" || installation?.injection === "both"
        ? launch?.required
          ? "launch.outdated.steam"
          : "launch.outdated.windows"
        : "umm.update.outdatedSubtitle",
    ] as const;
  if (installation?.installed && needsLaunchOption(launch))
    return ["launch.missing.title", "launch.missing.subtitle"] as const;
  return installation?.installed
    ? (["manager.connected.title", "manager.connected.subtitle"] as const)
    : (["manager.connect.title", "manager.connect.subtitle"] as const);
}

/** What the Steam launch option row says, and which button it shows. */
function launchRow(installation: Installation | undefined, launch: LaunchInfo) {
  if (launch.state === "set")
    return { text: "launch.row.set", tone: "success", action: null } as const;
  // Pasting before UMM's run.sh exists would point Steam at a file that is not there yet.
  if (!canWriteLaunchOption(launch))
    return installation?.installed
      ? ({ text: "launch.row.manual", tone: "warning", action: "howTo" } as const)
      : ({ text: "launch.row.manualLater", tone: "warning", action: null } as const);
  if (installation?.installed && !installation.updateAvailable)
    return { text: "launch.row.missing", tone: "warning", action: "add" } as const;
  if (installation?.installed && installation.assemblyPatchKept)
    return { text: "launch.row.missing", tone: "warning", action: "add" } as const;
  return {
    text: installation?.installed ? "launch.row.pending" : "launch.row.pendingInstall",
    tone: "warning",
    action: null,
  } as const;
}

const stepKeys: Record<LaunchStep, string> = {
  quit: "launch.steps.quit",
  install: "launch.steps.install",
  relaunch: "launch.steps.relaunch",
};

/**
 * The steps of a run that closes Steam, written while the engine works. The middle step says
 * what the engine does: only the launch option, a first install, or one that also undoes the old
 * patch.
 */
function LaunchSteps({ step, installKey }: { step: LaunchStep; installKey: string }) {
  const { t } = useTranslation();
  const order: LaunchStep[] = ["quit", "install", "relaunch"];
  const current = order.indexOf(step);
  return (
    <ol className="launch-steps" aria-label={t("launch.steps.label")}>
      {order.map((item, index) => {
        const state = index < current ? "done" : index === current ? "active" : "pending";
        const key = item === "install" ? installKey : stepKeys[item];
        return (
          <li key={item} data-state={state}>
            <span className="launch-step-icon">
              {state === "done" ? (
                <Icon name="ready" size={20} className="text-success" />
              ) : state === "active" ? (
                <Icon name="loading" size={20} className="animate-spin text-brand-text" />
              ) : (
                <span className="launch-step-dot" />
              )}
            </span>
            <span>
              <strong>{t(key)}</strong>
              <small>{t(`${key}.${state}`)}</small>
            </span>
          </li>
        );
      })}
    </ol>
  );
}

export function GameSetupCard({
  installation,
  busy,
  loading,
  choose,
  refresh,
  compact = false,
  addLaunchOption,
  showLaunchGuide,
  verifyGameFiles,
  platform,
}: {
  installation?: Installation;
  busy: boolean;
  loading: boolean;
  choose(): void;
  refresh(): void;
  compact?: boolean;
  /** Opens the paste guide or starts writing the launch option; the install page passes these. */
  addLaunchOption?(): void;
  showLaunchGuide?(reason: string | null): void;
  /** Opens Steam's file check, offered when the old patch could not be undone exactly. */
  verifyGameFiles?(): void;
  platform?: string;
}) {
  const { t } = useTranslation();
  const phase = useUmmUpdateStore((state) => state.phase);
  const step = useUmmUpdateStore((state) => state.step);
  const kind = useUmmUpdateStore((state) => state.kind);
  const completed = useUmmUpdateStore((state) => state.completed);
  const restoreInexact = useUmmUpdateStore((state) => state.restoreInexact);
  const launch = installation?.launch ?? null;
  // An installed UMM older than the bundled one: the card asks for the update instead.
  const outdated = !!installation?.installed && installation.updateAvailable;
  const finished =
    phase !== "updating" &&
    !!completed &&
    completed !== "option" &&
    !!installation?.installed &&
    launch?.required === true &&
    launch.state === "set";
  const [title, subtitle] = overviewKeys(installation, outdated, finished);
  const method =
    installation?.injection && installation.injection !== "none"
      ? installation.injection
      : installation?.doorstopInstalled
        ? "doorstop"
        : null;
  const summary = !installation?.installed
    ? t("install.notInstalled")
    : [
        t("onboarding.mods.installed"),
        shortVersion(installation.version),
        method ? t(`install.method.${method}`) : null,
      ]
        .filter((part) => !!part)
        .join(" · ");
  const row = launch?.required ? launchRow(installation, launch) : null;
  const steamNotice =
    phase === "idle" &&
    !!launch?.steamRunning &&
    canWriteLaunchOption(launch) &&
    (!installation?.installed || outdated || installation.assemblyPatchKept);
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
          <div aria-live="polite">
            <h2>
              {step
                ? t(step === "quit" ? "launch.progress.quitTitle" : "launch.progress.workTitle")
                : t(title)}
            </h2>
            <p>
              {step
                ? t(step === "quit" ? "launch.progress.quitBody" : "launch.progress.workBody")
                : t(subtitle)}
            </p>
          </div>
        </div>
      )}
      {step ? (
        <LaunchSteps
          step={step}
          installKey={
            kind === "option"
              ? "launch.steps.option"
              : // The status still describes the game before this run, so it tells if a patch goes.
                installation?.injection === "assembly" || installation?.injection === "both"
                ? "launch.steps.install"
                : "launch.steps.installFresh"
          }
        />
      ) : (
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
          {row && launch && (
            <div className="setup-row">
              <span
                className={`setup-row-icon ${row.tone === "success" ? "text-success" : "text-warning"}`}
              >
                <Icon name="sliders" size={25} />
              </span>
              <div className="min-w-0 flex-1">
                <strong>{t("launch.row.title")}</strong>
                <p>{t(row.text)}</p>
              </div>
              {row.action === "add" && addLaunchOption && (
                <Button
                  size="small"
                  onClick={addLaunchOption}
                  disabled={busy || installation?.gameRunning}
                >
                  {t("launch.row.add")}
                </Button>
              )}
              {row.action === "howTo" && showLaunchGuide && (
                <Button size="small" onClick={() => showLaunchGuide(launch.reason)} disabled={busy}>
                  {t("launch.row.howTo")}
                </Button>
              )}
            </div>
          )}
        </div>
      )}
      {steamNotice && (
        <p className="setup-note">
          <Icon name="clock" size={16} />
          {t(installation?.installed ? "launch.steamOpenUpdate" : "launch.steamOpenInstall")}
        </p>
      )}
      {finished && platform === "macos" && (
        <div className="launch-callout" role="note">
          <Icon name="alert" size={18} className="text-warning" />
          <div>
            <strong>{t("launch.done.finderTitle")}</strong>
            <p>{t("launch.done.finderBody")}</p>
          </div>
        </div>
      )}
      {completed && completed !== "option" && restoreInexact && phase !== "updating" && (
        <div className="launch-callout" role="note">
          <Icon name="info" size={18} className="text-warning" />
          <div>
            <strong>{t("launch.restore.title")}</strong>
            <p>{t("launch.restore.body")}</p>
          </div>
          {verifyGameFiles && (
            <Button size="small" onClick={verifyGameFiles}>
              {t("umm.action.steamVerify")}
              <Icon name="external" size={16} />
            </Button>
          )}
        </div>
      )}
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
