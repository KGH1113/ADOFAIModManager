import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { useApi } from "@/api/app-api-provider";
import { useManager } from "@/app/manager-provider";
import { DOWNLOAD_PAGE } from "@/components/updates/appimage-migration";
import type { Installation } from "@/models/installation/installation-model";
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
const externalActions = new Set<UmmFailureAction>([
  "windowsSecurity",
  "appManagement",
  "steamVerify",
  "downloadPage",
  "contact",
]);

/**
 * The i18n context a guide is worded for: the UMM update (none), a first install or repair,
 * or moving the mods out of the macOS app bundle. Keys with the suffix fall back to the update's.
 */
export type FailureContext = "install" | "move" | undefined;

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
  context?: FailureContext,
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

/** What a failure guide needs from the run that failed. */
export interface FailureGuideHost {
  failure: UmmFailure | null;
  open: boolean;
  context?: FailureContext;
  /** The line above the title, saying what did not finish. */
  eyebrow: string;
  close(): void;
  retry(): void;
  retryElevated(): void;
  /** Closes the guide and forgets the failure, before the game is chosen again or refreshed. */
  reset(): void;
}

/** Explains a failed UMM update, install or mod move: what to try, what is left, and the details. */
export function FailureGuideDialog({ host }: { host: FailureGuideHost }) {
  const { t } = useTranslation();
  const api = useApi();
  const { game, busy } = useManager();
  const navigate = usePreferences((state) => state.navigate);
  const [details, setDetails] = useState(false);
  const [copied, setCopied] = useState(false);
  const { failure, context } = host;
  useEffect(() => {
    if (!host.open) {
      setDetails(false);
      setCopied(false);
    }
  }, [host.open]);
  if (!failure) return null;
  const guide = guideFor(failure, game.runtime?.platform ?? "");
  const steps = Array.from({ length: guide.steps }, (_, i) => `${guide.key}.step${i + 1}`);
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
        return host.retry();
      case "elevated":
        return host.retryElevated();
      case "windowsSecurity":
        return open(api.desktop.openSystemLink("windows_security"));
      case "appManagement":
        return open(api.desktop.openSystemLink("app_management"));
      case "steamVerify":
        return open(api.desktop.openSystemLink("steam_verify", game.data?.gamePath));
      case "openGameFolder":
        return open(api.desktop.reveal(game.data?.gameRoot ?? failure.path ?? ""));
      // Both start over: the toast offers the run again if it is still needed.
      case "chooseGame":
        host.reset();
        return void game.chooseGame();
      case "refresh":
        host.reset();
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
      open={host.open}
      onOpenChange={(value) => {
        if (!value) host.close();
      }}
      eyebrow={
        <>
          <Icon name="alert" size={16} />
          {host.eyebrow}
        </>
      }
      title={t(`${guide.key}.title`, { context })}
      description={t(guide.reasonKey, { ...guide.values, context })}
      locked={busy}
      className="umm-failure-dialog"
      footer={
        <div className="dialog-actions">
          <Button onClick={host.close} disabled={busy}>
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
                  host.close();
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
