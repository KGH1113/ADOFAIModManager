import { AnimatePresence, motion } from "motion/react";
import { useEffect, useRef } from "react";
import { useTranslation } from "react-i18next";
import { useApi } from "@/api/app-api-provider";
import { useManager } from "@/app/manager-provider";
import { FailureGuideDialog } from "@/components/installation/failure-guide";
import { LaunchDialogs } from "@/components/installation/launch-dialogs";
import { AppModsToast } from "@/components/mods/app-mods";
import { useGameLaunch } from "@/hooks/installation/use-game-launch";
import { useUmmUpdate } from "@/hooks/installation/use-umm-update";
import { describeUmmUpdate } from "@/models/installation/installation-model";
import { canWriteLaunchOption, needsLaunchOption } from "@/models/installation/launch-option";
import { guideFor, shortVersion } from "@/models/installation/umm-update-failure";
import { Button } from "@/shared/ui/button";
import { Icon } from "@/shared/ui/icon";
import { usePreferences } from "@/state/preferences/preferences-store";

const DONE_MS = 4500;
type UmmUpdate = ReturnType<typeof useUmmUpdate>;

/** Says what did not finish: the update, a first install or repair, or only the launch option. */
function failedTitleKey(kind: UmmUpdate["kind"], place: "toast" | "dialog") {
  if (kind === "install" || kind === "repair") return "umm.failure.eyebrowInstall";
  if (kind === "option") return "umm.failure.eyebrowOption";
  return place === "toast" ? "umm.update.failedTitle" : "umm.failure.eyebrow";
}

/**
 * Keeps the update dialogs available in both the manager and setup guide,
 * and clears the finished toast after its timeout.
 */
export function UmmUpdateHost() {
  const update = useUmmUpdate();
  const finish = useRef(update.finish);
  finish.current = update.finish;

  useEffect(() => {
    if (update.phase !== "done") return;
    // Steam starting again can cover AMM; the toast waits until AMM is in front to count down.
    let timer: number | undefined;
    const start = () => {
      if (timer === undefined) timer = window.setTimeout(() => finish.current(), DONE_MS);
    };
    if (document.hasFocus()) start();
    else window.addEventListener("focus", start, { once: true });
    return () => {
      window.removeEventListener("focus", start);
      window.clearTimeout(timer);
    };
  }, [update.phase]);

  return (
    <>
      <UmmFailureDialog update={update} />
      <LaunchDialogs update={update} />
    </>
  );
}

export function UmmUpdateToast() {
  const update = useUmmUpdate();
  const { t } = useTranslation();
  const { game, locked } = useManager();
  const welcomeOpen = usePreferences((state) => state.welcomeOpen);
  const page = usePreferences((state) => state.page);
  const api = useApi();
  const launch = useGameLaunch();
  const installation = game.data;
  // The old patch was kept on purpose: only the launch option is left, not the whole update.
  const kept =
    !!installation?.installed &&
    installation.assemblyPatchKept &&
    needsLaunchOption(installation.launch);
  const offer =
    update.phase === "idle" && !!installation?.updateAvailable && !kept && !update.dismissed;
  // Doorstop is in place but Steam's launch option is not, so Steam starts the game without mods.
  const optionMissing =
    update.phase === "idle" &&
    !update.dismissed &&
    !!installation?.installed &&
    needsLaunchOption(installation.launch) &&
    (kept || (!installation.updateAvailable && installation.launch?.state === "missing")) &&
    update.dialog === null;
  const fromToast = update.source === "toast";
  // The install page explains the update itself, so the toast slides away there.
  const visible =
    !welcomeOpen &&
    page !== "install" &&
    !!installation?.installed &&
    (offer ||
      optionMissing ||
      update.phase === "updating" ||
      (fromToast && (update.phase === "done" || update.phase === "failed")));
  const failed = update.phase === "failed" && update.failure;
  const launchFailed = !welcomeOpen && !visible && launch.failed;
  return (
    <div className="umm-toast-area">
      <AnimatePresence>
        {launchFailed && (
          <motion.section
            key="launch-toast"
            className="umm-toast umm-toast-failed"
            role="alert"
            aria-label={t("launch.toast.label")}
            initial={{ opacity: 0, y: 24 }}
            animate={{ opacity: 1, y: 0, transition: { duration: 0.32, ease: [0.16, 1, 0.3, 1] } }}
            exit={{ opacity: 0, transition: { duration: 0.24 } }}
          >
            <Icon name="alert" size={17} className="text-warning" />
            <strong>{t("launch.toast.failedTitle")}</strong>
            <span className="umm-toast-hint">{t("launch.toast.failedHint")}</span>
            <span className="umm-toast-actions">
              <Button variant="ghost" size="small" onClick={launch.dismissFailure}>
                {t("common.close")}
              </Button>
              <Button
                variant="primary"
                size="small"
                onClick={() => {
                  void launch.startLaunch(api);
                }}
              >
                {t("umm.action.retry")}
              </Button>
            </span>
          </motion.section>
        )}
        {visible && installation && (
          <motion.section
            key="umm-toast"
            className={`umm-toast ${failed ? "umm-toast-failed" : ""} ${
              update.phase === "updating" || update.phase === "done" ? "umm-toast-plain" : ""
            }`}
            role={failed ? "alert" : "status"}
            aria-label={t("umm.update.toastLabel")}
            initial={{ opacity: 0, y: 24 }}
            animate={{ opacity: 1, y: 0, transition: { duration: 0.32, ease: [0.16, 1, 0.3, 1] } }}
            exit={{ opacity: 0, transition: { duration: 0.24 } }}
          >
            {failed ? (
              <>
                <Icon name="alert" size={17} className="text-warning" />
                <strong>{t(failedTitleKey(update.kind, "toast"))}</strong>
                <span className="umm-toast-hint">
                  {t(`${guideFor(failed, game.runtime?.platform ?? "").key}.toast`)}
                </span>
                <span className="umm-toast-actions">
                  <Button variant="primary" size="small" onClick={update.openDetails}>
                    {t("umm.update.solution")}
                  </Button>
                  <Button
                    variant="ghost"
                    size="icon"
                    aria-label={t("umm.update.close")}
                    onClick={update.dismiss}
                  >
                    <Icon name="close" size={16} />
                  </Button>
                </span>
              </>
            ) : update.phase === "updating" ? (
              <>
                <Icon name="loading" size={17} className="animate-spin text-brand-text" />
                <strong>
                  {t(
                    update.step === "quit"
                      ? "launch.toast.quitting"
                      : update.step === "relaunch"
                        ? "launch.toast.relaunching"
                        : update.kind === "option"
                          ? "launch.running"
                          : "umm.update.updatingTitle",
                  )}
                </strong>
                <span className="umm-toast-hint">
                  {t(
                    update.step === "quit"
                      ? "launch.toast.quittingHint"
                      : "umm.update.updatingHint",
                  )}
                </span>
              </>
            ) : update.phase === "done" ? (
              <>
                <Icon name="check" size={17} className="text-success" />
                <strong>
                  {t(update.kind === "option" ? "launch.toast.optionDone" : "umm.update.doneTitle")}
                </strong>
                <span className="umm-toast-hint">
                  {installation.launch?.required
                    ? t("launch.toast.steamHint")
                    : shortVersion(installation.version)}
                </span>
              </>
            ) : optionMissing ? (
              <>
                <Icon name="sliders" size={17} className="text-warning" />
                <strong>{t(kept ? "launch.toast.keptTitle" : "launch.toast.missingTitle")}</strong>
                <span className="umm-toast-hint">
                  {t(kept ? "launch.toast.keptHint" : "launch.toast.missingHint")}
                </span>
                <span className="umm-toast-actions">
                  <Button variant="ghost" size="small" onClick={update.dismiss}>
                    {t("umm.update.later")}
                  </Button>
                  <Button
                    variant="primary"
                    size="small"
                    disabled={locked || installation.gameRunning}
                    onClick={() => {
                      if (canWriteLaunchOption(installation.launch))
                        void update.start("toast", "option");
                      else update.openManual(installation.launch?.reason ?? null);
                    }}
                  >
                    {t("launch.toast.add")}
                  </Button>
                </span>
              </>
            ) : (
              <>
                <Icon name="download" size={17} className="text-brand-text" />
                <strong>{t("umm.update.title")}</strong>
                {/* The update waits for the game to close; the running check enables it again. */}
                {installation.gameRunning ? (
                  <span className="umm-toast-hint umm-toast-hint-warning">
                    {t("umm.update.closeGame")}
                  </span>
                ) : (
                  <span className="umm-toast-hint">{describeUmmUpdate(installation)}</span>
                )}
                <span className="umm-toast-actions">
                  <Button variant="ghost" size="small" onClick={update.dismiss}>
                    {t("umm.update.later")}
                  </Button>
                  <Button
                    variant="primary"
                    size="small"
                    disabled={locked || installation.gameRunning}
                    onClick={() => {
                      void update.start("toast");
                    }}
                  >
                    {t("umm.update.now")}
                  </Button>
                </span>
              </>
            )}
          </motion.section>
        )}
      </AnimatePresence>
      <AppModsToast blocked={visible || launchFailed} />
    </div>
  );
}

function UmmFailureDialog({ update }: { update: UmmUpdate }) {
  const { t } = useTranslation();
  return (
    <FailureGuideDialog
      host={{
        failure: update.failure,
        open: update.detailsOpen,
        // An install or repair words the guide as an install; `_install` keys fall back to the update's.
        context: update.kind === "install" || update.kind === "repair" ? "install" : undefined,
        eyebrow: t(failedTitleKey(update.kind, "dialog")),
        close: update.closeDetails,
        retry: () => void update.retry(),
        retryElevated: () => void update.retryElevated(),
        reset: () => {
          update.closeDetails();
          update.cancel();
        },
      }}
    />
  );
}

/**
 * The update button on the install page and in welcome. It stays off while ADOFAI runs;
 * the game card beside it asks to close the game.
 */
export function UmmUpdateButton() {
  const { t } = useTranslation();
  const update = useUmmUpdate();
  const { game, locked } = useManager();
  const updating = update.phase === "updating";
  return (
    <Button
      variant="primary"
      pending={updating}
      disabled={locked || !game.data?.detected || game.data.gameRunning}
      onClick={() => {
        void update.start("page");
      }}
    >
      {!updating && <Icon name="download" />}
      {t(updating ? "umm.update.running" : "umm.update.action")}
    </Button>
  );
}
