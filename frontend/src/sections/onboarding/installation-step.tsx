import { useEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { useApi } from "@/api/app-api-provider";
import { useManager } from "@/app/manager-provider";
import { GameSetupCard } from "@/components/installation/game-setup-card";
import { UmmUpdateButton } from "@/components/installation/umm-update";
import { StagedScene } from "@/components/onboarding/staged-scene";
import { useUmmUpdate } from "@/hooks/installation/use-umm-update";
import {
  canWriteLaunchOption,
  manualReasonKey,
  needsLaunchOption,
} from "@/models/installation/launch-option";
import { Button } from "@/shared/ui/button";
import { Icon } from "@/shared/ui/icon";
import { useUmmUpdateStore } from "@/state/installation/umm-update-store";
import "./installation-step.css";

const progressKeys = {
  install: "onboarding.install.progress.install",
  repair: "onboarding.install.progress.install",
  update: "onboarding.install.progress.update",
  option: "onboarding.install.progress.option",
} as const;

/** On macOS and Linux, the last welcome step says once more to start ADOFAI through Steam. */
export function ReadyLaunchNote() {
  const { t } = useTranslation();
  const { game } = useManager();
  if (!game.data?.installed || !game.data.launch?.required) return null;
  return (
    <div className="ready-launch" role="note">
      <Icon name="play" size={18} className="text-brand-text" />
      <div>
        <strong>{t("onboarding.launch.title")}</strong>
        <p>
          {t(
            game.runtime?.platform === "linux"
              ? "onboarding.ready.steam.linux"
              : "onboarding.ready.steam.macos",
          )}
        </p>
      </div>
    </div>
  );
}

/**
 * Installs UMM. On macOS and Linux this goes through the install page's Steam steps: pick the
 * account, quit Steam, install with the launch option, start Steam again, or paste the option by
 * hand. Welcome only goes on once Steam starts the game with mods, or the person has seen how to
 * paste the option.
 */
export function InstallationStep({ next }: { next(): void }) {
  const { t } = useTranslation();
  const api = useApi();
  const { game, busy, locked } = useManager();
  const update = useUmmUpdate();
  const installation = game.data;
  const launch = installation?.launch;
  const steam = !!launch?.required;
  const installed = !!installation?.installed;
  const missing = installed && needsLaunchOption(launch);
  // The old patch still loads mods until the option is in, so the update is not what is missing.
  const kept = missing && !!installation?.assemblyPatchKept;
  const outdated = installed && !!installation?.updateAvailable && !kept;
  // An old UMM on the assembly patch still loads mods; only the update notice applies to it.
  const patched = installation?.injection === "assembly" || installation?.injection === "both";
  const ready = installed && !outdated && !missing;
  const running = update.phase === "updating";
  const [manualSeen, setManualSeen] = useState(false);
  if (update.dialog === "manual" && !manualSeen) setManualSeen(true);
  const canContinue = ready || kept || (missing && manualSeen);
  const launchInstruction =
    launch?.state !== "unknown"
      ? "onboarding.launch.noMods"
      : launch.accountAmbiguous
        ? "launch.unknown.subtitle"
        : manualReasonKey(launch.reason);

  // The paste dialog's main button continues welcome while this step is open.
  const nextRef = useRef(next);
  nextRef.current = next;
  useEffect(() => {
    useUmmUpdateStore.setState({ manualContinue: () => nextRef.current() });
    return () => useUmmUpdateStore.setState({ manualContinue: null });
  }, []);

  const description = update.step
    ? t(
        update.step === "quit"
          ? "onboarding.install.progress.quit"
          : update.step === "relaunch"
            ? "onboarding.install.progress.relaunch"
            : progressKeys[update.kind],
      )
    : // What matters right now takes this one line, so nothing is stacked under the card and
      // the title stays where it is.
      outdated
      ? t("onboarding.install.outdated")
      : kept
        ? t("onboarding.launch.kept")
        : missing && !patched
          ? t(launchInstruction)
          : steam && ready
            ? t(
                launch?.proton
                  ? "onboarding.install.doneSteam.proton"
                  : game.runtime?.platform === "linux"
                    ? "onboarding.install.doneSteam.linux"
                    : "onboarding.install.doneSteam.macos",
              )
            : t(steam ? "onboarding.install.subtitleSteam" : "onboarding.install.subtitle");
  // Windows goes through the same flow too, so a failure opens its guide.
  const install = () => void update.start("page", "install");
  const addOption = () => {
    if (canWriteLaunchOption(launch)) void update.start("page", "option");
    else update.openManual(launch?.reason ?? null);
  };

  return (
    <StagedScene kind="installation">
      <div className="onboarding-install">
        <h1 id="onboarding-title" tabIndex={-1}>
          {t("onboarding.install.title")}
        </h1>
        {description && (
          <p className="scene-description" aria-live={update.step ? "polite" : undefined}>
            {description}
          </p>
        )}
        <GameSetupCard
          compact
          installation={installation}
          busy={locked}
          loading={game.isFetching}
          choose={() => {
            void game.chooseGame();
          }}
          refresh={() => {
            void game.refresh();
          }}
          addLaunchOption={() => {
            void update.start("page", "option");
          }}
          showLaunchGuide={update.openManual}
          verifyGameFiles={() => {
            void api.desktop.openSystemLink("steam_verify", game.data?.gamePath).catch(() => {});
          }}
        />
        <div className="onboarding-install-actions">
          {update.steamNotBack && !running && (
            <span className="onboarding-install-note">
              <span className="inline-warning">
                <Icon name="alert" size={16} />
                {t("onboarding.launch.steamNotBack")}
              </span>
              <Button size="small" onClick={() => void update.openSteam()}>
                {t("onboarding.launch.openSteam")}
              </Button>
            </span>
          )}
          {update.step === "quit" ? (
            <Button onClick={update.cancelQuit}>{t("common.cancel")}</Button>
          ) : outdated ? (
            <>
              <Button disabled={locked} onClick={next}>
                {t("onboarding.continue")}
              </Button>
              <UmmUpdateButton />
            </>
          ) : installed && canContinue ? (
            <>
              <span className="installed-label">
                <Icon name="check" />
                {t("onboarding.mods.installed")}
              </span>
              <Button variant="primary" disabled={locked} onClick={next}>
                {t("onboarding.continue")}
                <Icon name="right" />
              </Button>
            </>
          ) : installed ? (
            <Button
              variant="primary"
              pending={running}
              disabled={locked || !!installation?.gameRunning}
              onClick={addOption}
            >
              {!running && <Icon name="sliders" />}
              {t(
                running
                  ? "launch.running"
                  : launch?.accountAmbiguous
                    ? "launch.account.choose"
                    : canWriteLaunchOption(launch)
                      ? "launch.action.add"
                      : "launch.action.howTo",
              )}
            </Button>
          ) : (
            <Button
              variant="primary"
              pending={busy || running}
              disabled={locked || !installation?.detected || installation.gameRunning}
              onClick={install}
            >
              {!(busy || running) && <Icon name="download" />}
              {t("onboarding.umm.install")}
            </Button>
          )}
        </div>
      </div>
    </StagedScene>
  );
}
