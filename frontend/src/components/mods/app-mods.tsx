import { AnimatePresence, motion } from "motion/react";
import { useEffect, useRef } from "react";
import { useTranslation } from "react-i18next";
import { useManager } from "@/app/manager-provider";
import { FailureGuideDialog } from "@/components/installation/failure-guide";
import { useAppMods } from "@/hooks/mods/use-app-mods";
import { guideFor } from "@/models/installation/umm-update-failure";
import { Button } from "@/shared/ui/button";
import { Dialog } from "@/shared/ui/dialog";
import { Icon } from "@/shared/ui/icon";
import { usePreferences } from "@/state/preferences/preferences-store";

const DONE_MS = 4500;
type AppMods = ReturnType<typeof useAppMods>;

/** "…/ADanceOfFireAndIce.app/Mods": the last two folders, enough to tell the two Mods apart. */
export function shortPath(path: string) {
  const parts = path.split(/[\\/]/).filter(Boolean);
  return parts.length > 2 ? `…/${parts.slice(-2).join("/")}` : path;
}

/**
 * The confirmation and failure guide for moving the mods inside the macOS app bundle, available
 * from the toast and the mods page alike. It also clears the finished toast after its timeout.
 */
export function AppModsHost() {
  const { t } = useTranslation();
  const moves = useAppMods();
  const finish = useRef(moves.finish);
  finish.current = moves.finish;

  useEffect(() => {
    if (moves.phase !== "done") return;
    // The toast waits until AMM is in front to count down, as the UMM update's does.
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
  }, [moves.phase]);

  return (
    <>
      <AppModsDialog moves={moves} />
      <FailureGuideDialog
        host={{
          failure: moves.failure,
          open: moves.detailsOpen,
          context: "move",
          eyebrow: t("appMods.failed"),
          close: moves.closeDetails,
          retry: () => void moves.retry(),
          retryElevated: () => void moves.retry(),
          reset: moves.dismiss,
        }}
      />
    </>
  );
}

function AppModsDialog({ moves }: { moves: AppMods }) {
  const { t } = useTranslation();
  const { game, locked } = useManager();
  const running = !!game.data?.gameRunning;
  const from = game.data?.gamePath ? `${game.data.gamePath}/Mods` : "";
  const to = game.data?.modsPath ?? "";
  return (
    <Dialog
      open={moves.confirmOpen && moves.mods.length > 0}
      onOpenChange={(open) => {
        if (!open) moves.close();
      }}
      title={t("appMods.confirm.title", { count: moves.mods.length })}
      description={t("appMods.confirm.description")}
      className="launch-dialog app-mods-dialog"
      footer={
        <div className="dialog-actions">
          <Button onClick={moves.close}>{t("common.cancel")}</Button>
          <Button
            variant="primary"
            disabled={locked || running}
            onClick={() => {
              void moves.move();
            }}
          >
            {t("appMods.confirm.action")}
          </Button>
        </div>
      }
    >
      <p className="umm-failure-label">{t("appMods.confirm.list")}</p>
      <ul className="app-mods-list">
        {moves.mods.map((mod) => (
          <li key={mod.folder}>
            <span className="app-mods-initial" aria-hidden="true">
              {mod.name.slice(0, 1).toUpperCase()}
            </span>
            <span className="app-mods-name">
              <strong>{mod.name}</strong>
              {mod.version && <span>{mod.version}</span>}
            </span>
            <span className={`app-mods-state ${mod.alreadyInstalled ? "text-warning" : ""}`}>
              {t(mod.alreadyInstalled ? "appMods.confirm.exists" : "appMods.confirm.moves")}
            </span>
          </li>
        ))}
      </ul>
      {moves.mods.some((mod) => mod.alreadyInstalled) && (
        <p className="app-mods-note">
          <Icon name="info" size={15} />
          {t("appMods.confirm.existsNote")}
        </p>
      )}
      <div className="launch-option-box">
        <p className="umm-failure-label">{t("appMods.confirm.folder")}</p>
        <dl>
          <dt>{t("appMods.confirm.from")}</dt>
          <dd title={from}>{shortPath(from)}</dd>
          <dt>{t("appMods.confirm.to")}</dt>
          <dd title={to}>{shortPath(to)}</dd>
        </dl>
      </div>
      {running && <p className="inline-warning">{t("appMods.closeGame")}</p>}
    </Dialog>
  );
}

/**
 * Offers to move the mods inside the app bundle, then shows the move's progress and result. It
 * shares the area under the pages with the UMM update toast and waits while that one shows.
 * The mods page asks in its own list instead, so the offer stays off there.
 */
export function AppModsToast({ blocked }: { blocked: boolean }) {
  const { t } = useTranslation();
  const moves = useAppMods();
  const { game, locked } = useManager();
  const welcomeOpen = usePreferences((state) => state.welcomeOpen);
  const page = usePreferences((state) => state.page);
  const installation = game.data;
  const count = moves.mods.length;
  const offer = moves.phase === "idle" && count > 0 && !moves.dismissed && page !== "mods";
  const visible = !welcomeOpen && !blocked && !!installation && (offer || moves.phase !== "idle");
  const failed = moves.phase === "failed" ? moves.failure : null;
  const result = moves.result;
  const onlyKept = !!result && result.moved === 0 && result.kept > 0;
  return (
    <AnimatePresence>
      {visible && installation && (
        <motion.section
          key="app-mods-toast"
          className={`umm-toast ${failed ? "umm-toast-failed" : ""} ${
            moves.phase === "moving" || moves.phase === "done" ? "umm-toast-plain" : ""
          }`}
          role={failed ? "alert" : "status"}
          aria-label={t("appMods.toast.label")}
          initial={{ opacity: 0, y: 24 }}
          animate={{ opacity: 1, y: 0, transition: { duration: 0.32, ease: [0.16, 1, 0.3, 1] } }}
          exit={{ opacity: 0, transition: { duration: 0.24 } }}
        >
          {failed ? (
            <>
              <Icon name="alert" size={17} className="text-warning" />
              <strong>{t("appMods.failed")}</strong>
              <span className="umm-toast-hint">
                {count > 0
                  ? t("appMods.failedLeft", { count })
                  : t(`${guideFor(failed, game.runtime?.platform ?? "").key}.toast`, {
                      context: "move",
                    })}
              </span>
              <span className="umm-toast-actions">
                <Button variant="primary" size="small" onClick={moves.openDetails}>
                  {t("umm.update.solution")}
                </Button>
                <Button
                  variant="ghost"
                  size="icon"
                  aria-label={t("umm.update.close")}
                  onClick={moves.dismiss}
                >
                  <Icon name="close" size={16} />
                </Button>
              </span>
            </>
          ) : moves.phase === "moving" ? (
            <>
              <Icon name="loading" size={17} className="animate-spin text-brand-text" />
              <strong>{t("appMods.moving")}</strong>
              <span className="umm-toast-hint">{t("appMods.movingHint")}</span>
            </>
          ) : moves.phase === "done" ? (
            <>
              <Icon name="check" size={17} className="text-success" />
              <strong>
                {onlyKept
                  ? t("appMods.doneOnlyKept")
                  : t("appMods.done", { count: result?.moved ?? 0 })}
              </strong>
              <span className="umm-toast-hint">
                {onlyKept
                  ? t("appMods.doneOnlyKeptHint", { count: result.kept })
                  : result && result.kept > 0
                    ? t("appMods.doneKept", { count: result.kept })
                    : t("appMods.doneHint")}
              </span>
            </>
          ) : (
            <>
              <Icon name="folderMove" size={17} className="text-brand-text" />
              <strong>{t("appMods.toast.title", { count })}</strong>
              {/* Moving waits for the game to close; the running check enables it again. */}
              {installation.gameRunning ? (
                <span className="umm-toast-hint umm-toast-hint-warning">
                  {t("appMods.closeGame")}
                </span>
              ) : (
                <span className="umm-toast-hint">{t("appMods.toast.hint")}</span>
              )}
              <span className="umm-toast-actions">
                <Button variant="ghost" size="small" onClick={moves.later}>
                  {t("umm.update.later")}
                </Button>
                <Button
                  variant="primary"
                  size="small"
                  disabled={locked || installation.gameRunning}
                  onClick={moves.open}
                >
                  {t("appMods.toast.move")}
                </Button>
              </span>
            </>
          )}
        </motion.section>
      )}
    </AnimatePresence>
  );
}
