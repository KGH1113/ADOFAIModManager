import { AnimatePresence, motion } from "motion/react";
import { useEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { useApi } from "@/api/app-api-provider";
import { useManager } from "@/app/manager-provider";
import { LaunchDialogs } from "@/components/installation/launch-dialogs";
import { DOWNLOAD_PAGE } from "@/components/updates/appimage-migration";
import { useGameLaunch } from "@/hooks/installation/use-game-launch";
import { useUmmUpdate } from "@/hooks/installation/use-umm-update";
import { describeUmmUpdate, type Installation } from "@/models/installation/installation-model";
import { canWriteLaunchOption, needsLaunchOption } from "@/models/installation/launch-option";
import {
  guideFor,
  shortVersion,
  type UmmFailure,
  type UmmFailureAction,
} from "@/models/installation/umm-update-failure";
import { Button } from "@/shared/ui/button";
import { Dialog } from "@/shared/ui/dialog";
import { Icon } from "@/shared/ui/icon";
import { usePreferences } from "@/state/preferences/preferences-store";

const ISSUES_PAGE = "https://github.com/KGH1113/ADOFAIModManager/issues/new";
const DONE_MS = 4500;
const externalActions = new Set<UmmFailureAction>([
  "windowsSecurity",
  "appManagement",
  "steamVerify",
  "downloadPage",
  "contact",
]);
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
    </div>
  );
}

const platformNames: Record<string, string> = {
  windows: "Windows",
  macos: "macOS",
  linux: "Linux",
};

function timestamp(at: Date) {
  const pad = (value: number) => String(value).padStart(2, "0");
  return `${at.getFullYear()}-${pad(at.getMonth() + 1)}-${pad(at.getDate())} ${pad(
    at.getHours(),
  )}:${pad(at.getMinutes())}:${pad(at.getSeconds())}`;
}

/** The rows under "Error details", also used for the copied report. */
export function failureDetails(
  failure: UmmFailure,
  installation: Installation | undefined,
  runtime: { platform: string; version: string; arch?: string | null } | undefined,
  t: (key: string, values?: Record<string, string>) => string,
  context?: string,
) {
  const environment = [
    `AMM ${runtime?.version ?? "?"}`,
    [platformNames[runtime?.platform ?? ""] ?? runtime?.platform, runtime?.arch]
      .filter(Boolean)
      .join(" "),
    timestamp(failure.at),
  ]
    .filter(Boolean)
    .join(" · ");
  return [
    {
      label: t("umm.failure.detail.task"),
      value: t("umm.failure.taskValue", {
        from: shortVersion(installation?.version) || "?",
        to: shortVersion(installation?.bundledVersion) || "?",
        ...(context ? { context } : {}),
      }),
    },
    ...(failure.path ? [{ label: t("umm.failure.detail.file"), value: failure.path }] : []),
    { label: t("umm.failure.detail.message"), value: failure.detail ?? failure.message },
    { label: t("umm.failure.detail.environment"), value: environment },
  ];
}

function UmmFailureDialog({ update }: { update: UmmUpdate }) {
  const { t } = useTranslation();
  const api = useApi();
  const { game, busy } = useManager();
  const navigate = usePreferences((state) => state.navigate);
  const [details, setDetails] = useState(false);
  const [copied, setCopied] = useState(false);
  const failure = update.failure;
  useEffect(() => {
    if (!update.detailsOpen) {
      setDetails(false);
      setCopied(false);
    }
  }, [update.detailsOpen]);
  if (!failure) return null;
  const guide = guideFor(failure, game.runtime?.platform ?? "");
  const steps = Array.from({ length: guide.steps }, (_, i) => `${guide.key}.step${i + 1}`);
  // An install or repair words the guide as an install; `_install` keys fall back to the update's.
  const context = update.kind === "install" || update.kind === "repair" ? "install" : undefined;
  const rows = failureDetails(failure, game.data, game.runtime, t, context);
  const copy = async () => {
    const report = [
      t("umm.failure.reportTitle"),
      `${t("umm.failure.detail.code")}: ${failure.code}`,
      ...rows.map((row) => `${row.label}: ${row.value}`),
    ].join("\n");
    try {
      await navigator.clipboard.writeText(report);
      setCopied(true);
    } catch {
      setDetails(true);
    }
  };
  const open = (promise: Promise<void>) => {
    // The steps describe the manual route, so a link that fails to open is not an error.
    promise.catch(() => {});
  };
  const act = (action: UmmFailureAction) => {
    switch (action) {
      case "retry":
        return void update.retry();
      case "elevated":
        return void update.retryElevated();
      case "windowsSecurity":
        return open(api.desktop.openSystemLink("windows_security"));
      case "appManagement":
        return open(api.desktop.openSystemLink("app_management"));
      case "steamVerify":
        return open(api.desktop.openSystemLink("steam_verify", game.data?.gamePath));
      case "openGameFolder":
        return open(api.desktop.reveal(game.data?.gameRoot ?? failure.path ?? ""));
      // Both start over: the toast offers the update again if it is still needed.
      case "chooseGame":
        update.closeDetails();
        update.cancel();
        return void game.chooseGame();
      case "refresh":
        update.closeDetails();
        update.cancel();
        return void game.refresh();
      case "downloadPage":
        return open(api.desktop.openUrl(DOWNLOAD_PAGE));
      case "contact":
        return open(api.desktop.openUrl(ISSUES_PAGE));
      case "copyDetails":
        return void copy();
    }
  };
  const stateKey =
    failure.state === "partial"
      ? "umm.failure.partial"
      : failure.state === "unknown"
        ? "umm.failure.unknownState"
        : "umm.failure.kept";
  return (
    <Dialog
      open={update.detailsOpen}
      onOpenChange={(value) => {
        if (!value) update.closeDetails();
      }}
      eyebrow={
        <>
          <Icon name="alert" size={16} />
          {t(failedTitleKey(update.kind, "dialog"))}
        </>
      }
      title={t(`${guide.key}.title`, { context })}
      description={t(guide.reasonKey, { ...guide.values, context })}
      locked={busy}
      className="umm-failure-dialog"
      footer={
        <div className="dialog-actions">
          <Button onClick={update.closeDetails} disabled={busy}>
            {t("common.close")}
          </Button>
          {guide.actions.map((action, index) => (
            <Button
              key={action}
              variant={index === guide.actions.length - 1 ? "primary" : "secondary"}
              disabled={busy}
              onClick={() => act(action)}
            >
              {t(
                action === "copyDetails" && copied ? "umm.failure.copied" : `umm.action.${action}`,
                { context },
              )}
              {externalActions.has(action) && <Icon name="external" size={16} />}
            </Button>
          ))}
        </div>
      }
    >
      <p className="umm-failure-label">{t("umm.failure.stepsTitle")}</p>
      <ol className="umm-failure-steps">
        {steps.map((step) => (
          <li key={step}>{t(step, { context })}</li>
        ))}
      </ol>
      <p className="umm-failure-state">
        <Icon
          name={failure.state === "partial" || failure.state === "unknown" ? "info" : "check"}
          size={16}
          className={
            failure.state === "partial" || failure.state === "unknown"
              ? "text-warning"
              : "text-success"
          }
        />
        {t(stateKey, { context })}
      </p>
      <div className="umm-failure-details">
        <button
          type="button"
          className="umm-failure-toggle"
          aria-expanded={details}
          onClick={() => setDetails((value) => !value)}
        >
          {t("umm.failure.details")}
          <Icon name={details ? "up" : "down"} size={16} />
        </button>
        {details && (
          <>
            <dl>
              {rows.map((row) => (
                <div key={row.label} className="contents">
                  <dt>{row.label}</dt>
                  <dd>{row.value}</dd>
                </div>
              ))}
            </dl>
            <div className="umm-failure-detail-actions">
              <Button
                variant="ghost"
                size="small"
                onClick={() => {
                  void copy();
                }}
              >
                <Icon name="copy" size={16} />
                {t(copied ? "umm.failure.copied" : "umm.failure.copy")}
              </Button>
              <Button
                variant="ghost"
                size="small"
                onClick={() => {
                  update.closeDetails();
                  navigate("logs");
                }}
              >
                <Icon name="file" size={16} />
                {t("umm.failure.logs")}
              </Button>
            </div>
          </>
        )}
      </div>
    </Dialog>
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
