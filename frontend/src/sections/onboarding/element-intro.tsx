import { type ReactNode, useEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import noteWindow from "@/assets/onboarding/element/intro-deck/element-note.webp";
import gameSettings from "@/assets/onboarding/element/intro-deck/game-settings.jpg";
import koreanSettings from "@/assets/onboarding/element/intro-deck/game-settings-ko.jpg";
import noteIcon from "@/assets/onboarding/element/intro-deck/note-icon.png";
import { ElementGuideDialog } from "@/components/mods/element-guide-dialog";
import { Button } from "@/shared/ui/button";
import { Icon, type IconName } from "@/shared/ui/icon";
import { Popover, PopoverContent, PopoverTrigger } from "@/shared/ui/popover";
import { ElementTourMedia, type TourTopic, tourTopics } from "./element-tour-media";
import "./element-intro.css";

const icons: Record<TourTopic, IconName> = {
  overlay: "layout",
  keys: "keyboard",
  effects: "eye",
  input: "sliders",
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

function FirstLaunch({ shortcut, platform }: { shortcut: ReactNode; platform?: string }) {
  const { t, i18n } = useTranslation();
  return (
    <div className="launch-pair">
      <article className="launch-pane launch-game">
        <div className="launch-photo">
          <img
            className="launch-screen"
            src={i18n.resolvedLanguage === "ko" ? koreanSettings : gameSettings}
            alt={t("elementTour.launch.gameAlt")}
          />
        </div>
        <div className="launch-copy">
          <h2>{t("elementTour.launch.game")}</h2>
          <p>{t("elementTour.launch.gameIntro")}</p>
          <div className="launch-callout">
            {shortcut}
            <span>{t("elementTour.launch.openSettings")}</span>
          </div>
          <ElementGuideDialog topic="overlay">
            <Button className="launch-lesson" variant="ghost">
              {t("elementTour.launch.overlayLesson")}
              <Icon name="right" size={16} />
            </Button>
          </ElementGuideDialog>
        </div>
      </article>
      <article className="launch-pane launch-note">
        <div className="launch-photo">
          <img className="launch-screen" src={noteWindow} alt={t("elementTour.keys.alt")} />
        </div>
        <div className="launch-copy">
          <div className="launch-note-heading">
            <h2>
              <img className="launch-note-icon" src={noteIcon} alt="" />
              ElementNote
            </h2>
            <Popover>
              <PopoverTrigger asChild>
                <button
                  className="tour-about"
                  type="button"
                  aria-label={t("elementTour.launch.auto")}
                  title={t("elementTour.launch.auto")}
                >
                  <Icon name="info" size={16} />
                </button>
              </PopoverTrigger>
              <PopoverContent className="tour-related" aria-label={t("elementTour.launch.auto")}>
                <strong>{t("elementTour.launch.auto")}</strong>
                <p>{t("elementTour.launch.autoBody")}</p>
              </PopoverContent>
            </Popover>
          </div>
          <p>{t("elementTour.launch.noteIntro")}</p>
          <div className="launch-note-location">
            <Icon className="launch-location-icon" name="external" size={16} />
            {t(
              `elementTour.launch.${platform === "windows" ? "windows" : platform === "macos" ? "mac" : "other"}`,
            )}
          </div>
          <ElementGuideDialog topic="keys">
            <Button className="launch-lesson" variant="ghost">
              {t("elementTour.launch.keyLesson")}
              <Icon name="right" size={16} />
            </Button>
          </ElementGuideDialog>
        </div>
      </article>
    </div>
  );
}

export function ElementIntro({
  actions,
  status,
  installation,
  shortcut,
  platform,
}: {
  actions: ReactNode;
  status: ReactNode;
  installation: "enabled" | "disabled" | "absent";
  shortcut: ReactNode;
  platform?: string;
}) {
  const { t } = useTranslation();
  const [launch, setLaunch] = useState(installation === "enabled");
  const [topic, setTopic] = useState<TourTopic>("overlay");
  const title = useRef<HTMLHeadingElement>(null);
  const previous = useRef(launch);
  useEffect(() => {
    if (installation === "enabled") title.current?.focus({ preventScroll: true });
  }, [installation]);
  useEffect(() => {
    if (previous.current === launch) return;
    previous.current = launch;
    title.current?.focus();
  }, [launch]);
  return (
    <section className="element-tour-scroll" aria-labelledby="onboarding-title">
      <div className="element-tour">
        <div className="tour-mast">
          <header className="tour-header">
            <div>
              <div className="tour-product">
                <h1 id="onboarding-title" ref={title} tabIndex={-1}>
                  {launch ? t("elementTour.launch.title") : "Element"}
                </h1>
                {!launch && <RelatedMods />}
              </div>
              <p>{t(launch ? "elementTour.launch.lead" : "elementTour.lead")}</p>
            </div>
            <div className="tour-actions">{actions}</div>
          </header>
          {status}
          {installation === "disabled" && (
            <p className="inline-warning">{t("onboarding.element.intro.disabled")}</p>
          )}
        </div>
        {launch ? (
          <FirstLaunch shortcut={shortcut} platform={platform} />
        ) : (
          <div className="tour-body">
            <ElementTourMedia key={topic} topic={topic} />
            <div className="tour-index">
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
              <ElementGuideDialog topic={topic}>
                <button type="button" className="tour-how">
                  <Icon name="book" size={16} />
                  {t(`elementTour.${topic}.lesson`)}
                  <Icon name="right" size={15} />
                </button>
              </ElementGuideDialog>
            </div>
          </div>
        )}
        <footer className="tour-foot">
          {launch ? (
            <>
              <span className="tour-foot-message">
                <Icon name="book" size={17} />
                {t("elementTour.launch.return")}
              </span>
              <Button size="small" variant="ghost" onClick={() => setLaunch(false)}>
                <Icon name="left" size={16} />
                {t("elementTour.features")}
              </Button>
            </>
          ) : (
            <>
              <span className="tour-foot-message">
                <img src={noteIcon} alt="" />
                {t("elementTour.noteBundled")}
              </span>
              <Button size="small" variant="ghost" onClick={() => setLaunch(true)}>
                {t("elementTour.firstLaunch")}
                <Icon name="right" size={16} />
              </Button>
            </>
          )}
        </footer>
      </div>
    </section>
  );
}
