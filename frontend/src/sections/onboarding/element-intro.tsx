import { type ReactNode, useState } from "react";
import { useTranslation } from "react-i18next";
import { Icon, type IconName } from "@/shared/ui/icon";
import { ElementTourMedia, type TourTopic, tourTopics } from "./element-tour-media";
import "./element-intro.css";

const icons: Record<TourTopic, IconName> = {
  overlay: "layout",
  keys: "keyboard",
  effects: "eye",
  input: "sliders",
  settings: "settings",
};

export function ElementIntro({
  action,
  status,
  disabled,
}: {
  action: ReactNode;
  /** Install progress and warnings under the heading. */
  status?: ReactNode;
  /** Installed but switched off in the mod list. */
  disabled: boolean;
}) {
  const { t } = useTranslation();
  const [topic, setTopic] = useState<TourTopic>("overlay");
  return (
    <section className="element-tour-scroll" aria-labelledby="onboarding-title">
      <div className="element-tour">
        <div className="tour-mast">
          <header className="tour-header">
            <div>
              <h1 id="onboarding-title" tabIndex={-1}>
                Element
              </h1>
              <p>{t("elementTour.lead")}</p>
            </div>
            <div className="tour-actions">{action}</div>
          </header>
          <div className="tour-status">
            {status}
            {disabled && <p className="inline-warning">{t("onboarding.element.intro.disabled")}</p>}
          </div>
        </div>
        <div className="tour-body">
          <ElementTourMedia topic={topic} />
          <fieldset className="tour-choices" aria-label={t("onboarding.element.features")}>
            {tourTopics.map((item) => (
              <button
                type="button"
                key={item}
                aria-controls="element-topic-preview"
                aria-pressed={topic === item}
                onClick={() => setTopic(item)}
              >
                <Icon name={icons[item]} size={21} />
                <span>
                  <strong>{t(`elementTour.${item}.label`)}</strong>
                  <small>{t(`elementTour.${item}.hint`)}</small>
                </span>
                <Icon name="right" size={15} />
              </button>
            ))}
          </fieldset>
        </div>
      </div>
    </section>
  );
}
