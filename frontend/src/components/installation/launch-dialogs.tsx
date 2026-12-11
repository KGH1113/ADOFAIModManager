import { useState } from "react";
import { useTranslation } from "react-i18next";
import { useApi } from "@/api/app-api-provider";
import { useManager } from "@/app/manager-provider";
import { useGameLaunch } from "@/hooks/installation/use-game-launch";
import { useUmmUpdate } from "@/hooks/installation/use-umm-update";
import { keepsOwnOptions, manualReasonKey } from "@/models/installation/launch-option";
import { Button } from "@/shared/ui/button";
import { Dialog } from "@/shared/ui/dialog";
import { Icon } from "@/shared/ui/icon";

type UmmUpdate = ReturnType<typeof useUmmUpdate>;

/** The Steam dialogs of a macOS or Linux run, mounted once beside the update toast. */
export function LaunchDialogs({ update }: { update: UmmUpdate }) {
  return (
    <>
      <AccountDialog update={update} />
      <SteamQuitDialog update={update} />
      <SteamStillOpenDialog update={update} />
      <ManualOptionDialog update={update} />
      <NoOptionDialog />
    </>
  );
}

function AccountDialog({ update }: { update: UmmUpdate }) {
  const { t } = useTranslation();
  const { game } = useManager();
  const accounts = game.data?.launch?.accounts ?? [];
  const [picked, setPicked] = useState<string | null>(null);
  const selected = picked ?? accounts.find((account) => account.mostRecent)?.id ?? accounts[0]?.id;
  return (
    <Dialog
      open={update.dialog === "account"}
      onOpenChange={(open) => {
        if (!open) update.closeDialog();
      }}
      title={t("launch.account.title")}
      description={t("launch.account.body")}
      className="launch-dialog"
    >
      <fieldset className="launch-accounts">
        <legend className="sr-only">{t("launch.account.legend")}</legend>
        {accounts.map((account) => (
          <label
            key={account.id}
            className="launch-account"
            data-selected={account.id === selected}
          >
            <input
              type="radio"
              name="steam-account"
              checked={account.id === selected}
              onChange={() => setPicked(account.id)}
            />
            <span className="launch-account-avatar" aria-hidden="true">
              {account.avatar ? (
                <img src={account.avatar} alt="" width={36} height={36} />
              ) : (
                account.name.slice(0, 1).toUpperCase()
              )}
            </span>
            <span className="launch-account-name">
              <strong>{account.name}</strong>
              {account.accountName && account.accountName !== account.name && (
                <small>{t("launch.account.login", { name: account.accountName })}</small>
              )}
            </span>
            <small className={account.mostRecent ? "text-brand-text" : undefined}>
              {t(
                account.mostRecent
                  ? "launch.account.recent"
                  : account.hasGame
                    ? "launch.account.played"
                    : "launch.account.notPlayed",
              )}
            </small>
          </label>
        ))}
      </fieldset>
      <p className="launch-dialog-note">
        {t("launch.account.unsure")}{" "}
        <button type="button" className="text-link" onClick={() => void update.pasteInstead()}>
          {t("launch.account.paste")}
        </button>
      </p>
      <div className="dialog-actions">
        <Button onClick={update.closeDialog}>{t("common.cancel")}</Button>
        <Button
          variant="primary"
          disabled={!selected}
          onClick={() => {
            if (selected) void update.pickAccount(selected);
          }}
        >
          {t("launch.account.confirm")}
        </Button>
      </div>
    </Dialog>
  );
}

function SteamQuitDialog({ update }: { update: UmmUpdate }) {
  const { t } = useTranslation();
  const { game } = useManager();
  const launch = game.data?.launch;
  const current = launch?.current?.trim() ?? "";
  return (
    <Dialog
      open={update.dialog === "quit"}
      onOpenChange={(open) => {
        if (!open) update.closeDialog();
      }}
      title={t("launch.quit.title")}
      description={t("launch.quit.body")}
      className="launch-dialog"
    >
      <p className="umm-failure-label">{t("launch.quit.effects")}</p>
      <ul className="launch-effects">
        <li>
          <Icon name="download" size={18} />
          {t("launch.quit.downloads")}
        </li>
        <li>
          <Icon name="user" size={18} />
          {t("launch.quit.friends")}
        </li>
        <li>
          <Icon name="play" size={18} />
          {t("launch.quit.games")}
        </li>
      </ul>
      {launch?.option && (
        <div className="launch-option-box">
          <p className="umm-failure-label">{t("launch.quit.optionTitle")}</p>
          <dl>
            <dt>{t("launch.quit.now")}</dt>
            <dd>{current || t("launch.quit.empty")}</dd>
            <dt>{t("launch.quit.after")}</dt>
            <dd>{launch.option}</dd>
          </dl>
          {/* Only when something of theirs is left beside AMM's own value. */}
          {current && keepsOwnOptions(launch.option) && <p>{t("launch.quit.keep")}</p>}
        </div>
      )}
      <div className="dialog-actions">
        <Button onClick={update.closeDialog}>{t("common.cancel")}</Button>
        <Button variant="primary" onClick={() => void update.quitSteam()}>
          {t(`launch.quit.confirm.${update.kind}`)}
        </Button>
      </div>
    </Dialog>
  );
}

function SteamStillOpenDialog({ update }: { update: UmmUpdate }) {
  const { t } = useTranslation();
  const { game } = useManager();
  const platform = game.runtime?.platform === "linux" ? "linux" : "macos";
  // Flatpak Steam often ignores the request to quit, so the dialog says to quit it by hand.
  const flatpak = !!game.data?.gamePath?.includes("/.var/app/com.valvesoftware.Steam/");
  return (
    <Dialog
      open={update.dialog === "stillOpen"}
      onOpenChange={(open) => {
        if (!open) update.closeDialog();
      }}
      eyebrow={
        <>
          <Icon name="alert" size={16} />
          {t("launch.stillOpen.eyebrow")}
        </>
      }
      title={t("launch.stillOpen.title")}
      description={t(flatpak ? "launch.stillOpen.body.flatpak" : "launch.stillOpen.body")}
      className="umm-failure-dialog"
    >
      <p className="umm-failure-label">{t("umm.failure.stepsTitle")}</p>
      <ol className="umm-failure-steps">
        <li>{t("launch.stillOpen.step1")}</li>
        <li>{t(`launch.stillOpen.step2.${platform}`)}</li>
        <li>{t(`launch.stillOpen.step3.${platform}`)}</li>
      </ol>
      <p className="umm-failure-state">
        <Icon name="check" size={16} className="text-success" />
        {t("launch.stillOpen.state")}
      </p>
      <div className="dialog-actions">
        <Button onClick={update.closeDialog}>{t("common.close")}</Button>
        <Button onClick={() => void update.pasteInstead()}>{t("launch.stillOpen.paste")}</Button>
        <Button variant="primary" onClick={() => void update.retry()}>
          {t("umm.action.retry")}
        </Button>
      </div>
    </Dialog>
  );
}

function ManualOptionDialog({ update }: { update: UmmUpdate }) {
  const { t } = useTranslation();
  const { game } = useManager();
  const launch = game.data?.launch;
  const [copied, setCopied] = useState(false);
  const reason = update.manualReason;
  const option = launch?.option ?? "";
  const current = launch?.current?.trim() ?? "";
  const conflict = reason === "steam_option_conflict";
  const copy = async () => {
    try {
      await navigator.clipboard.writeText(option);
      setCopied(true);
    } catch {
      setCopied(false);
    }
  };
  return (
    <Dialog
      open={update.dialog === "manual"}
      onOpenChange={(open) => {
        if (!open) {
          setCopied(false);
          update.closeDialog();
        }
      }}
      eyebrow={
        <>
          <Icon name="info" size={16} />
          {t("launch.manual.eyebrow")}
        </>
      }
      title={t("launch.manual.title")}
      description={`${t(manualReasonKey(reason))} ${t(
        game.data?.assemblyPatchKept ? "launch.manual.patchKept" : "launch.manual.installed",
      )}`}
      className="launch-dialog launch-manual"
    >
      {reason === "steam_not_found" && (
        <p className="launch-dialog-note">{t("launch.manual.notSteam")}</p>
      )}
      <p className="umm-failure-label">{t("umm.failure.stepsTitle")}</p>
      <ol className="umm-failure-steps">
        <li>{t("launch.manual.step1")}</li>
        <li>
          {t("launch.manual.step2")}
          <div className="launch-copy">
            <code>{option}</code>
            <Button size="small" onClick={() => void copy()}>
              <Icon name={copied ? "check" : "copy"} size={16} />
              {t(copied ? "launch.manual.copied" : "launch.manual.copy")}
            </Button>
          </div>
          {conflict ? (
            <span className="launch-copy-note text-warning">{t("launch.manual.replaces")}</span>
          ) : (
            current && <span className="launch-copy-note">{t("launch.manual.keeps")}</span>
          )}
        </li>
        <li>{t("launch.manual.step3")}</li>
      </ol>
      <p className="umm-failure-state">
        <Icon name="play" size={16} />
        {t("launch.manual.after")}
      </p>
      <div className="dialog-actions">
        {reason === "steam_not_found" && (
          <Button
            onClick={() => {
              setCopied(false);
              update.closeDialog();
              void game.chooseGame();
            }}
          >
            {t("launch.manual.chooseGame")}
          </Button>
        )}
        {update.manualContinue ? (
          // Welcome goes on to its next step; the option is checked again when the game starts.
          <>
            <Button
              onClick={() => {
                setCopied(false);
                update.closeDialog();
                void game.refresh();
              }}
            >
              {t("common.close")}
            </Button>
            <Button
              variant="primary"
              onClick={() => {
                const next = update.manualContinue;
                setCopied(false);
                update.closeDialog();
                void game.refresh();
                next?.();
              }}
            >
              {t("onboarding.continue")}
              <Icon name="right" />
            </Button>
          </>
        ) : (
          <Button
            variant="primary"
            onClick={() => {
              setCopied(false);
              update.closeDialog();
              void game.refresh();
            }}
          >
            {t("launch.manual.done")}
          </Button>
        )}
      </div>
    </Dialog>
  );
}

function NoOptionDialog() {
  const { t } = useTranslation();
  const launch = useGameLaunch();
  const update = useUmmUpdate();
  const api = useApi();
  return (
    <Dialog
      open={launch.noOptionOpen}
      onOpenChange={(open) => {
        if (!open) launch.closeNoOption();
      }}
      title={t(launch.unverified ? "launch.noOption.unknownTitle" : "launch.noOption.title")}
      description={t(launch.unverified ? "launch.noOption.unknownBody" : "launch.noOption.body")}
      className="launch-dialog"
    >
      <div className="dialog-actions">
        <Button
          onClick={() => {
            launch.closeNoOption();
            void launch.startLaunch(api);
          }}
        >
          {t("launch.noOption.withoutMods")}
        </Button>
        <Button
          variant="primary"
          onClick={() => {
            launch.closeNoOption();
            void update.start("page", "option", true);
          }}
        >
          {t("launch.noOption.addAndLaunch")}
        </Button>
      </div>
    </Dialog>
  );
}
