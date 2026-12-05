import { useEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { usePageActive } from "@/hooks/shared/use-page-active";
import { Icon } from "@/shared/ui/icon";

// The edit cuts from the width setting to gameplay at four seconds.
const shapeResultTime = 5.75;

export function ElementFilmPlayer({
  src,
  poster,
  name,
  kind,
  startPlaying = false,
}: {
  src: string;
  poster: string;
  name: string;
  kind: "viewer" | "shape" | "original";
  startPlaying?: boolean;
}) {
  const { t } = useTranslation();
  const player = useRef<HTMLVideoElement>(null);
  const [duration, setDuration] = useState(0);
  const [time, setTime] = useState(0);
  const [playing, setPlaying] = useState(false);
  const [slow, setSlow] = useState(false);
  const [failed, setFailed] = useState(false);
  const active = usePageActive(false);
  useEffect(() => {
    if (!active && player.current && !player.current.paused) player.current.pause();
  }, [active]);

  function seek(to: number) {
    if (!player.current || !duration) return;
    player.current.currentTime = Math.min(Math.max(0, to), duration);
    setTime(player.current.currentTime);
  }
  function playPause() {
    const video = player.current;
    if (!video) return;
    if (!video.paused) {
      video.pause();
      return;
    }
    if (video.ended) seek(0);
    void video.play().catch((error: Error) => {
      if (error.name !== "AbortError") setFailed(true);
    });
  }
  return (
    <div className="element-film-player">
      <div className="element-film-frame">
        {failed ? (
          <img src={poster} alt={name} />
        ) : (
          <video
            ref={player}
            src={src}
            poster={poster}
            muted
            playsInline
            autoPlay={startPlaying}
            preload="metadata"
            aria-label={name}
            onLoadedMetadata={(e) => setDuration(e.currentTarget.duration)}
            onPlay={() => setPlaying(true)}
            onPause={() => setPlaying(false)}
            onTimeUpdate={(e) => setTime(e.currentTarget.currentTime)}
            onError={() => setFailed(true)}
          />
        )}
      </div>
      {failed ? (
        <p role="status">{t("onboarding.video.unavailable")}</p>
      ) : (
        <div className="element-film-controls">
          <button
            type="button"
            onClick={playPause}
            aria-label={t(`onboarding.element.film.${playing ? "pause" : "play"}`)}
          >
            <Icon size={18} name={playing ? "pause" : "play"} />
          </button>
          <input
            type="range"
            min={0}
            max={duration || 1}
            value={Math.min(time, duration)}
            step={0.05}
            disabled={!duration}
            aria-label={t("onboarding.element.film.seek")}
            aria-valuetext={t("onboarding.element.film.seconds", { count: Math.floor(time) })}
            onChange={(event) => seek(event.currentTarget.valueAsNumber)}
          />
          {kind === "viewer" ? (
            <button
              type="button"
              aria-pressed={slow}
              onClick={() => {
                if (player.current) player.current.playbackRate = slow ? 1 : 0.5;
                setSlow(!slow);
              }}
            >
              {t("onboarding.element.film.slow")}
            </button>
          ) : kind === "shape" ? (
            <button
              type="button"
              disabled={!duration}
              onClick={() => {
                player.current?.pause();
                seek(time >= 4 ? 0 : shapeResultTime);
              }}
            >
              {t(`onboarding.element.film.${time >= 4 ? "setting" : "result"}`)}
              <Icon size={16} name="right" />
            </button>
          ) : null}
        </div>
      )}
    </div>
  );
}
