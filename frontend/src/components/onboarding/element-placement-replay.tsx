import { type PointerEvent, useId, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import placed from "@/assets/onboarding/element/field-guide/accuracy-in-play.webp";
import frames from "@/assets/onboarding/element/field-guide/placement-replay.webp";
import { Button } from "@/shared/ui/button";
import { Icon } from "@/shared/ui/icon";
import "./element-placement-replay.css";

// The eight consecutive frames begin at 01:49.55 in the original recording.
// The captured text's height determines which frame is nearest to the pointer.
const textCenters = [0.667, 0.631, 0.593, 0.447, 0.317, 0.269, 0.254, 0.236];
const last = textCenters.length - 1;

export function ElementPlacementReplay() {
  const { t } = useTranslation();
  const hint = useId();
  const refocusSlider = useRef(false);
  const [frame, setFrame] = useState(0);
  const [inPlay, setInPlay] = useState(false);
  function follow(event: PointerEvent<HTMLInputElement>) {
    const bounds = event.currentTarget.getBoundingClientRect();
    const y = (event.clientY - bounds.top) / bounds.height;
    setFrame(
      textCenters.reduce(
        (closest, center, i) =>
          Math.abs(y - center) < Math.abs(y - textCenters[closest]) ? i : closest,
        0,
      ),
    );
  }
  return (
    <div className="element-placement-replay">
      <div className="placement-film-stage">
        {inPlay ? (
          <img className="placement-film" src={placed} alt={t("elementGuide.place.alt")} />
        ) : (
          <div
            className="placement-film"
            style={{
              backgroundImage: `url("${frames}")`,
              backgroundPosition: `${((frame % 4) * 100) / 3}% ${Math.floor(frame / 4) * 100}%`,
            }}
          >
            <input
              ref={(node) => {
                if (node && refocusSlider.current) {
                  refocusSlider.current = false;
                  node.focus({ preventScroll: true });
                }
              }}
              type="range"
              min={0}
              max={last}
              step={1}
              value={frame}
              aria-orientation="vertical"
              aria-label={t("elementReplay.drag")}
              aria-describedby={hint}
              onChange={(event) => setFrame(event.currentTarget.valueAsNumber)}
              onPointerDown={(event) => {
                if (event.button !== 0 || !event.isPrimary) return;
                event.preventDefault();
                event.currentTarget.focus({ preventScroll: true });
                event.currentTarget.setPointerCapture(event.pointerId);
                follow(event);
              }}
              onPointerMove={(event) => {
                if (event.currentTarget.hasPointerCapture(event.pointerId)) follow(event);
              }}
              onPointerUp={(event) => {
                if (event.currentTarget.hasPointerCapture(event.pointerId)) {
                  follow(event);
                  event.currentTarget.releasePointerCapture(event.pointerId);
                }
              }}
            />
          </div>
        )}
      </div>
      <div className="placement-film-actions">
        {!inPlay && (
          <div className="placement-film-hint">
            <strong>{t("elementReplay.drag")}</strong>
            <span id={hint}>{t("elementReplay.keys")}</span>
          </div>
        )}
        <Button
          size="small"
          disabled={!inPlay && frame !== last}
          onClick={() => {
            setInPlay(!inPlay);
            if (inPlay) {
              refocusSlider.current = true;
              setFrame(0);
            }
          }}
        >
          <Icon name={inPlay ? "refresh" : "play"} size={16} />
          {t(inPlay ? "elementReplay.again" : "elementReplay.show")}
        </Button>
      </div>
    </div>
  );
}
