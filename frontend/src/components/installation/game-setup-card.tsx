import { type CSSProperties, useEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import type { Installation } from "@/models/installation/installation-model";
import {
  canWriteLaunchOption,
  type LaunchInfo,
  manualReasonKey,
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
  platform: string | undefined,
) {
  const launch = installation?.launch;
  // Right after a run, the subtitle says how a launch outside Steam goes without mods.
  if (platformDone)
    return [
      "launch.done.title",
      launch?.proton
        ? "launch.done.subtitle.proton"
        : platform === "linux"
          ? "launch.done.subtitle.linux"
          : "launch.done.subtitle.macos",
    ] as const;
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
  if (installation?.installed && launch?.state === "unknown")
    return [
      "launch.unknown.title",
      launch.accountAmbiguous ? "launch.unknown.subtitle" : manualReasonKey(launch.reason),
    ] as const;
  if (installation?.installed && needsLaunchOption(launch))
    return ["launch.missing.title", "launch.missing.subtitle"] as const;
  return installation?.installed
    ? (["manager.connected.title", "manager.connected.subtitle"] as const)
    : (["manager.connect.title", "manager.connect.subtitle"] as const);
}

/**
 * What the Steam launch option row says, and which button it shows. While Steam is open, the row
 * also says AMM closes it for a moment, so no separate note is needed.
 */
function launchRow(installation: Installation | undefined, launch: LaunchInfo, steamOpen: boolean) {
  if (launch.state === "set")
    return { text: "launch.row.set", tone: "success", action: null } as const;
  // Writing only the option needs AMM's Doorstop in place: with an update or install still to
  // come, the account is picked during that run and the row says the option comes with it.
  const optionOnly =
    !!installation?.installed && (!installation.updateAvailable || installation.assemblyPatchKept);
  if (launch.accountAmbiguous && optionOnly)
    return { text: "launch.unknown.row", tone: "warning", action: "account" } as const;
  // Pasting before UMM's run.sh exists would point Steam at a file that is not there yet.
  if (!canWriteLaunchOption(launch))
    return installation?.installed
      ? ({ text: "launch.row.manual", tone: "warning", action: "howTo" } as const)
      : ({ text: "launch.row.manualLater", tone: "warning", action: null } as const);
  if (optionOnly)
    return {
      text: steamOpen ? "launch.row.missingSteam" : "launch.row.missing",
      tone: "warning",
      action: "add",
    } as const;
  const pending = installation?.installed ? "launch.row.pending" : "launch.row.pendingInstall";
  return {
    text: steamOpen ? `${pending}Steam` : pending,
    tone: "warning",
    action: null,
  } as const;
}

/**
 * One line that ends in "…" when it does not fit. Hovering slides it so its end shows, which is
 * the part of a game path that tells folders apart; the title keeps the whole text.
 */
function SlidingText({ text }: { text: string }) {
  const outer = useRef<HTMLSpanElement>(null);
  const [shift, setShift] = useState(0);
  // Hovering is only a visual aid: the title carries the whole text for every other way in.
  useEffect(() => {
    const line = outer.current;
    if (!line) return;
    // The line does not wrap, so whatever runs past its width is the part to slide into view.
    const slide = () => setShift(Math.max(0, line.scrollWidth - line.clientWidth));
    const reset = () => setShift(0);
    line.addEventListener("mouseenter", slide);
    line.addEventListener("mouseleave", reset);
    return () => {
      line.removeEventListener("mouseenter", slide);
      line.removeEventListener("mouseleave", reset);
    };
  }, []);
  return (
    <span
      ref={outer}
      className="sliding-text"
      data-sliding={shift > 0 || undefined}
      style={
        {
          "--slide": `${-shift}px`,
          "--slide-time": `${Math.min(6, Math.max(1.2, shift / 70))}s`,
        } as CSSProperties
      }
    >
      <span>{text}</span>
    </span>
  );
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
  // A pasted launch option leaves the old patch for the update to take out, so the card keeps
  // asking for that update instead of saying all is set beside the Update UMM button.
  const finished =
    phase !== "updating" &&
    !!completed &&
    completed !== "option" &&
    !outdated &&
    !!installation?.installed &&
    launch?.required === true &&
    launch.state === "set";
  const [title, subtitle] = overviewKeys(installation, outdated, finished, platform);
  const method =
    installation?.injection && installation.injection !== "none"
      ? installation.injection
      : installation?.doorstopInstalled
        ? "doorstop"
        : null;
  const summary = !installation?.installed
    ? t("install.notInstalled")
    : [
        t(method ? `install.installedWith.${method}` : "onboarding.mods.installed"),
        shortVersion(installation.version),
      ]
        .filter((part) => !!part)
        .join(" · ");
  // The old patch was taken out without a clean backup: the UMM row suggests Steam's file check.
  const restoreNote =
    !!completed && completed !== "option" && restoreInexact && phase !== "updating";
  const row = launch?.required
    ? launchRow(installation, launch, phase === "idle" && !!launch.steamRunning)
    : null;
  const both = installation?.injection === "both";
  // The engine's warnings are English notes for the log. The one the person can act on, a
  // UMM settings file that a repair rewrites, goes in the UMM row; an install writes it anyway.
  const configRepair =
    !!installation?.installed &&
    !restoreNote &&
    !both &&
    !!installation.warning?.includes("Config.xml");
  const ummWhy = restoreNote
    ? t("launch.restore.body")
    : both
      ? t("install.bothMethods")
      : configRepair
        ? installation?.warning
        : null;
  const running = !!installation?.gameRunning;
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
            <span className={`setup-row-icon ${running ? "text-warning" : ""}`}>
              <Icon name="folder" size={25} />
            </span>
            <div className="min-w-0 flex-1">
              <strong>{t("얼불춤")}</strong>
              <p
                className={`setup-path ${running ? "text-warning" : ""}`}
                title={installation?.gamePath ?? undefined}
              >
                <SlidingText
                  text={
                    loading
                      ? t("common.loading")
                      : running
                        ? t("setup.gameRunning")
                        : installation?.detected
                          ? (installation.gamePath ?? "")
                          : t("onboarding.game.missing")
                  }
                />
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
            <div className="min-w-0 flex-1">
              <strong>Unity Mod Manager</strong>
              <p className="truncate" title={ummWhy ?? undefined}>
                {summary}
                {/* A kept old patch also counts as outdated, but its UMM can already be the new one. */}
                {outdated &&
                  installation?.bundledVersion &&
                  shortVersion(installation.bundledVersion) !==
                    shortVersion(installation.version) && (
                    <span className="text-brand-text">
                      {" · "}
                      {t("umm.update.newVersion", {
                        version: shortVersion(installation.bundledVersion),
                      })}
                    </span>
                  )}
                {(restoreNote || both || configRepair) && (
                  <span className="text-warning">
                    {" · "}
                    {t(
                      restoreNote
                        ? "launch.restore.row"
                        : both
                          ? "install.bothMethods.row"
                          : "install.configRepair.row",
                    )}
                    {!configRepair && <span className="sr-only"> {ummWhy}</span>}
                  </span>
                )}
              </p>
            </div>
            {restoreNote && verifyGameFiles && (
              <Button
                size="small"
                onClick={() => {
                  verifyGameFiles();
                  // Steam's check takes it from here; the suggestion has done its job.
                  useUmmUpdateStore.setState({ restoreInexact: false });
                }}
                title={t("launch.restore.body")}
              >
                {t("launch.restore.verify")}
                <Icon name="external" size={16} />
              </Button>
            )}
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
              {(row.action === "add" || row.action === "account") && addLaunchOption && (
                <Button
                  size="small"
                  onClick={addLaunchOption}
                  disabled={busy || installation?.gameRunning}
                >
                  {t(row.action === "account" ? "launch.account.choose" : "launch.row.add")}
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
    </section>
  );
}
