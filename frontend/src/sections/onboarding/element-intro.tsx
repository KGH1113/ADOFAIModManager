import { type ReactNode, useState } from "react";
import { useTranslation } from "react-i18next";
import { Icon, type IconName } from "@/shared/ui/icon";
import { Popover, PopoverContent, PopoverTrigger } from "@/shared/ui/popover";
import { ElementTourMedia, type TourTopic, tourTopics } from "./element-tour-media";
import "./element-intro.css";

const icons: Record<TourTopic, IconName> = {
  overlay: "layout",
  keys: "keyboard",
  effects: "eye",
  input: "sliders",
  settings: "settings",
};

function RelatedMods() {
  const { t } = useTranslation();
  return (
    <Popover>
      <PopoverTrigger asChild>
        <button
          className="tour-about"
          type="button"
          aria-label={t("elementTour.related")}
          title={t("elementTour.related")}
        >
          <Icon name="info" />
        </button>
      </PopoverTrigger>
      <PopoverContent className="tour-related" aria-label={t("elementTour.related")}>
        <strong>{t("elementTour.related")}</strong>
        <dl>
          {[
            ["JipperResourcePack", "jrp"],
            ["KeyboardChatterBlocker", "kcb"],
            ["Enhanced Effect Remover", "eer"],
          ].map(([name, key]) => (
            <div key={key}>
              <dt>{name}</dt>
              <dd>{t(`elementTour.related.${key}`)}</dd>
            </div>
          ))}
        </dl>
      </PopoverContent>
    </Popover>
  );
}

export function ElementIntro({
  actions,
  status,
  disabled,
}: {
  actions: ReactNode;
  status: ReactNode;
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
              <div className="tour-product">
                <h1 id="onboarding-title" tabIndex={-1}>
                  Element
                </h1>
                <RelatedMods />
              </div>
              <p>{t("elementTour.lead")}</p>
            </div>
            <div className="tour-actions">{actions}</div>
          </header>
          {status}
          {disabled && <p className="inline-warning">{t("onboarding.element.intro.disabled")}</p>}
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
