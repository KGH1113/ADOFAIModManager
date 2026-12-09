import { AnimatePresence, motion } from "motion/react";
import { useEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { useApi } from "@/api/app-api-provider";
import { useManager } from "@/app/manager-provider";
import { DOWNLOAD_PAGE } from "@/components/updates/appimage-migration";
import { useUmmUpdate } from "@/hooks/installation/use-umm-update";
import { describeUmmUpdate, type Installation } from "@/models/installation/installation-model";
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
const WAIT_POLL_MS = 2000;
const externalActions = new Set<UmmFailureAction>([
  "windowsSecurity",
  "appManagement",
  "steamVerify",
  "downloadPage",
  "contact",
]);
type UmmUpdate = ReturnType<typeof useUmmUpdate>;

/**
 * Mounted once beside the manager: the update toast, the failure guide and the
 * timers that wait for ADOFAI to close and clear the finished toast.
 */
export function UmmUpdateHost() {
  const update = useUmmUpdate();
  const { game } = useManager();
  const resume = useRef(update.resume);
  resume.current = update.resume;
  const finish = useRef(update.finish);
  finish.current = update.finish;
  const refetch = game.refetch;

  useEffect(() => {
    if (update.phase !== "waiting") return;
    let stopped = false;
    const timer = window.setInterval(async () => {
      const result = await refetch();
      if (stopped || !result.data || result.data.gameRunning) return;
      stopped = true;
      window.clearInterval(timer);
      void resume.current();
    }, WAIT_POLL_MS);
    return () => {
      stopped = true;
      window.clearInterval(timer);
    };
  }, [update.phase, refetch]);

  useEffect(() => {
    if (update.phase !== "done") return;
    const timer = window.setTimeout(() => finish.current(), DONE_MS);
    return () => window.clearTimeout(timer);
  }, [update.phase]);

  return (
    <>
      <UmmUpdateToast update={update} />
      <UmmFailureDialog update={update} />
    </>
  );
}

function UmmUpdateToast({ update }: { update: UmmUpdate }) {
  const { t } = useTranslation();
  const { game, locked } = useManager();
  const welcomeOpen = usePreferences((state) => state.welcomeOpen);
  const page = usePreferences((state) => state.page);
  const installation = game.data;
  const offer = update.phase === "idle" && !!installation?.updateAvailable && !update.dismissed;
  const fromToast = update.source === "toast";
  // The install page explains the update itself, so the toast slides away there.
  const visible =
    !welcomeOpen &&
    page !== "install" &&
    !!installation?.installed &&
    (offer ||
      update.phase === "waiting" ||
      update.phase === "updating" ||
      (fromToast && (update.phase === "done" || update.phase === "failed")));
  const failed = update.phase === "failed" && update.failure;
  return (
    <div className="umm-toast-layer">
      <AnimatePresence>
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
            exit={{ opacity: 0, y: "150%", transition: { duration: 0.24, ease: [0.4, 0, 1, 1] } }}
          >
            {failed ? (
              <>
                <Icon name="alert" size={17} className="text-warning" />
                <strong>{t("umm.update.failedTitle")}</strong>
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
            ) : update.phase === "waiting" ? (
              <>
                <Icon name="clock" size={17} className="text-muted-foreground" />
                <strong>{t("umm.update.waitingTitle")}</strong>
                <span className="umm-toast-hint">{t("umm.update.waitingHint")}</span>
                <span className="umm-toast-actions">
                  <Button variant="ghost" size="small" onClick={update.cancel}>
                    {t("common.cancel")}
                  </Button>
                </span>
              </>
            ) : update.phase === "updating" ? (
              <>
                <Icon name="loading" size={17} className="animate-spin text-brand-text" />
                <strong>{t("umm.update.updatingTitle")}</strong>
                <span className="umm-toast-hint">{t("umm.update.updatingHint")}</span>
              </>
            ) : update.phase === "done" ? (
              <>
                <Icon name="check" size={17} className="text-success" />
                <strong>{t("umm.update.doneTitle")}</strong>
                <span className="umm-toast-hint">{shortVersion(installation.version)}</span>
              </>
            ) : (
              <>
                <Icon name="download" size={17} className="text-brand-text" />
                <strong>{t("umm.update.title")}</strong>
                <span className="umm-toast-hint">{describeUmmUpdate(installation)}</span>
                <span className="umm-toast-actions">
                  <Button variant="ghost" size="small" onClick={update.dismiss}>
                    {t("umm.update.later")}
                  </Button>
                  <Button
                    variant="primary"
                    size="small"
                    disabled={locked}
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
  const rows = failureDetails(failure, game.data, game.runtime, t);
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
        return open(api.desktop.openSystemLink("steam_verify"));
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
          {t("umm.failure.eyebrow")}
        </>
      }
      title={t(`${guide.key}.title`)}
      description={t(guide.reasonKey, guide.values)}
      locked={busy}
      className="umm-failure-dialog"
    >
      <p className="umm-failure-label">{t("umm.failure.stepsTitle")}</p>
      <ol className="umm-failure-steps">
        {steps.map((step) => (
          <li key={step}>{t(step)}</li>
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
        {t(stateKey)}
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
            {t(action === "copyDetails" && copied ? "umm.failure.copied" : `umm.action.${action}`)}
            {externalActions.has(action) && <Icon name="external" size={16} />}
          </Button>
        ))}
      </div>
    </Dialog>
  );
}

/** The update button on the install page and in welcome, including the wait for ADOFAI to close. */
export function UmmUpdateButton() {
  const { t } = useTranslation();
  const update = useUmmUpdate();
  const { game, locked } = useManager();
  if (update.phase === "waiting")
    return (
      <>
        <Button variant="primary" pending disabled>
          {t("umm.update.waitingButton")}
        </Button>
        <Button variant="ghost" size="small" onClick={update.cancel}>
          {t("common.cancel")}
        </Button>
      </>
    );
  const updating = update.phase === "updating";
  return (
    <Button
      variant="primary"
      pending={updating}
      disabled={locked || !game.data?.detected}
      onClick={() => {
        void update.start("page");
      }}
    >
      {!updating && <Icon name="download" />}
      {t(updating ? "umm.update.running" : "umm.update.action")}
    </Button>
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
