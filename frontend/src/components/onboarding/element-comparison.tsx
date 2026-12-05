import { type CSSProperties, useState } from "react";
import { useTranslation } from "react-i18next";
import { Icon } from "@/shared/ui/icon";
import "./element-comparison.css";

export function ElementComparison({ before, after }: { before: string; after: string }) {
  const { t, i18n } = useTranslation();
  const [position, setPosition] = useState(50);
  const format = new Intl.NumberFormat(i18n.language, { style: "percent" });
  const beforeLabel = t("onboarding.element.film.before");
  const afterLabel = t("onboarding.element.film.after");

  return (
    <div className="element-comparison" style={{ "--reveal": `${position}%` } as CSSProperties}>
      <div className="element-comparison-after">
        <img src={after} alt="" draggable={false} />
        <span>{afterLabel}</span>
      </div>
      <div className="element-comparison-before">
        <img src={before} alt="" draggable={false} />
        <span>{beforeLabel}</span>
      </div>
      <input
        className="element-comparison-slider"
        type="range"
        min={0}
        max={100}
        step={1}
        value={position}
        aria-label={t("onboarding.element.film.drag")}
        aria-valuetext={`${beforeLabel} ${format.format(position / 100)}, ${afterLabel} ${format.format((100 - position) / 100)}`}
        onChange={(event) => setPosition(event.currentTarget.valueAsNumber)}
      />
      <div className="element-comparison-divider" aria-hidden="true">
        <span className="element-comparison-grip">
          <Icon name="left" size={18} />
          <Icon name="right" size={18} />
        </span>
      </div>
    </div>
  );
}
