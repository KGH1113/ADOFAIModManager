import { useEffect, useId } from "react";
import { useTranslation } from "react-i18next";
import { useApi } from "@/api/app-api-provider";
import { useManager } from "@/app/manager-provider";
import { LAUNCH_TIMEOUT_MS, useGameLaunch } from "@/hooks/installation/use-game-launch";
import { Icon } from "@/shared/ui/icon";
import { Popover, PopoverContent, PopoverTrigger } from "@/shared/ui/popover";
import { useGameLaunchStore } from "@/state/installation/game-launch-store";

const STEAM_POLL_MS = 2_000;
/**
 * How long a Steam that was just started gets before the game request goes out again. A request
 * sent while Steam is still starting can be dropped; asking again once it is up starts the game.
 */
export const STEAM_SETTLE_MS = 10_000;

/** Three bars of a rhythm meter: ADOFAI is running. */
function RhythmBars() {
  return (
    <svg width="16" height="16" viewBox="0 0 24 24" fill="currentColor" aria-hidden="true">
      <rect x="4.5" y="10" width="3.5" height="10" rx="1.75" />
      <rect x="10.25" y="4" width="3.5" height="16" rx="1.75" />
      <rect x="16" y="12" width="3.5" height="8" rx="1.75" />
    </svg>
  );
}

/**
 * "Launch game" at the bottom of the sidebar, on every OS. It starts the game through Steam,
 * so Steam applies the launch option UnityDoorstop needs; the line under it says what happens.
 */
export function GameLaunchButton() {
  const { t } = useTranslation();
  const api = useApi();
  const { game } = useManager();
  const launch = useGameLaunch();
  const running = !!game.data?.gameRunning;
  const launching = launch.launching;
  const noteId = useId();

  useEffect(() => {
    // A game that is running is no failed launch, even if the wait ran out while minimized.
    if (running) useGameLaunchStore.setState({ launching: null, failed: false });
  }, [running]);

  useEffect(() => {
    if (!launching) return;
    const timeout = window.setTimeout(
      () => {
        // The running check pauses while the window is hidden, so ask once more before failing.
        void api.installation
          .isGameRunning()
          .catch(() => false)
          .then((started) => useGameLaunchStore.setState({ launching: null, failed: !started }));
      },
      Math.max(0, launching.at + LAUNCH_TIMEOUT_MS - Date.now()),
    );
    // "Starting Steam…" turns into "Starting the game…" once Steam is up.
    const poll = launching.steam
      ? undefined
      : window.setInterval(() => {
          void api.installation
            .isSteamRunning()
            .then((steam) => {
              const current = useGameLaunchStore.getState().launching;
              if (steam && current && !current.steam)
                useGameLaunchStore.setState({
                  launching: { ...current, steam: true, steamAt: Date.now() },
                });
            })
            .catch(() => {});
        }, STEAM_POLL_MS);
    return () => {
      window.clearTimeout(timeout);
      if (poll) window.clearInterval(poll);
    };
  }, [launching, api]);

  useEffect(() => {
    if (!launching?.steamAt || launching.resent) return;
    const { at, gamePath } = launching;
    const timer = window.setTimeout(
      () => {
        void api.installation
          .isGameRunning()
          .catch(() => true)
          .then((started) => {
            const current = useGameLaunchStore.getState().launching;
            if (started || current?.at !== at) return;
            useGameLaunchStore.setState({ launching: { ...current, resent: true } });
            void api.desktop.openSystemLink("steam_run", gamePath).catch(() => {});
          });
      },
      Math.max(0, launching.steamAt + STEAM_SETTLE_MS - Date.now()),
    );
    return () => window.clearTimeout(timer);
  }, [launching, api]);

  if (!launch.visible) return null;
  const { status } = launch;
  const title = t(status === "running" ? "launch.button.running" : "launch.button.title");
  // Without the launch option the line above the button says what happens, so the button
  // itself keeps its usual words.
  const sub = t(`launch.button.sub.${status === "noOption" ? "ready" : status}`);
  const enabled = status === "ready" || status === "noOption";
  const note = status === "noOption";
  const noteTitle = t(
    launch.unverified ? "launch.button.note.unknownTitle" : "launch.button.note.noOptionTitle",
  );
  const noteBody = t(
    launch.unverified ? "launch.button.note.unknownBody" : "launch.button.note.noOptionBody",
  );
  return (
    <>
      {/* Only the warning shows; pressing it opens the explanation beside the sidebar, so
          nothing in the sidebar moves. */}
      {note && (
        <div className="game-launch-note">
          <Popover>
            <PopoverTrigger asChild>
              <button type="button" className="game-launch-note-toggle">
                <Icon name="alert" size={14} />
                <span>{noteTitle}</span>
                <Icon name="right" size={14} className="game-launch-note-chevron" />
              </button>
            </PopoverTrigger>
            <PopoverContent
              side="right"
              align="end"
              sideOffset={18}
              className="game-launch-popover"
              aria-label={noteTitle}
            >
              <strong>{noteTitle}</strong>
              <p>{noteBody}</p>
            </PopoverContent>
          </Popover>
          {/* The launch button reads the explanation too, popover open or not. */}
          <span id={noteId} className="sr-only">
            {noteBody}
          </span>
        </div>
      )}
      <button
        type="button"
        className="game-launch"
        data-status={status}
        disabled={!enabled}
        aria-label={`${title}, ${sub}`}
        aria-describedby={note ? noteId : undefined}
        onClick={() => void launch.press(api)}
        data-testid="game-launch"
      >
        <span className="game-launch-icon">
          {status === "running" ? (
            <RhythmBars />
          ) : status === "steam" || status === "starting" ? (
            <Icon name="loading" size={18} className="animate-spin" />
          ) : status === "busy" || status === "locked" ? (
            <Icon name="clock" size={18} />
          ) : (
            <Icon name="play" size={18} />
          )}
        </span>
        <span className="game-launch-text">
          <strong>{title}</strong>
          <small>{sub}</small>
        </span>
      </button>
    </>
  );
}
