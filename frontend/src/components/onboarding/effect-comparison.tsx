import { type CSSProperties, useState } from "react";
import { useTranslation } from "react-i18next";
import after from "@/assets/onboarding/effects/after.webp";
import before from "@/assets/onboarding/effects/before.webp";
import { Icon } from "@/shared/ui/icon";
import "./effect-comparison.css";

/** One moment of the same level with and without its visual effects, split by a draggable line. */
export function EffectComparison() {
  const { t, i18n } = useTranslation();
  const [position, setPosition] = useState(50);
  const format = new Intl.NumberFormat(i18n.language, { style: "percent" });
  const beforeLabel = t("onboarding.effects.before");
  const afterLabel = t("onboarding.effects.after");

  return (
    <div className="effect-comparison" style={{ "--reveal": `${position}%` } as CSSProperties}>
      <div className="effect-comparison-after">
        <img src={after} alt="" draggable={false} />
        <span>{afterLabel}</span>
      </div>
      <div className="effect-comparison-before">
        <img src={before} alt="" draggable={false} />
        <span>{beforeLabel}</span>
      </div>
      <input
        className="effect-comparison-slider"
        type="range"
        min={0}
        max={100}
        step={1}
        value={position}
        aria-label={t("onboarding.effects.drag")}
        aria-valuetext={`${beforeLabel} ${format.format(position / 100)}, ${afterLabel} ${format.format((100 - position) / 100)}`}
        onChange={(event) => setPosition(event.currentTarget.valueAsNumber)}
      />
      <div className="effect-comparison-divider" aria-hidden="true">
        <span className="effect-comparison-grip">
          <Icon name="left" size={18} />
          <Icon name="right" size={18} />
        </span>
      </div>
    </div>
  );
}
