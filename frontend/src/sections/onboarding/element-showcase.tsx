import { type ReactNode, useState } from "react";
import { useTranslation } from "react-i18next";
import chatterEn from "@/assets/onboarding/element/chatter-en.png";
import chatterKo from "@/assets/onboarding/element/chatter-ko.png";
import clean from "@/assets/onboarding/element/effects-off.webp";
import original from "@/assets/onboarding/element/effects-on.webp";
import keyPoster from "@/assets/onboarding/element/key-input.jpg";
import keyClip from "@/assets/onboarding/element/key-input.mp4";
import shapePoster from "@/assets/onboarding/element/shape-story.jpg";
import shapeClip from "@/assets/onboarding/element/shape-story.mp4";
import playPoster from "@/assets/onboarding/element/showcase.jpg";
import playClip from "@/assets/onboarding/element/showcase.mp4";
import { ElementComparison } from "@/components/onboarding/element-comparison";
import { ElementFilmPlayer } from "@/components/onboarding/element-film-player";
import { Button } from "@/shared/ui/button";
import { Icon } from "@/shared/ui/icon";
import "./element-showcase.css";

const chapters = ["effects", "viewer", "shape", "keys"] as const;
type Chapter = (typeof chapters)[number];

export function ElementShowcase({
  actions,
  status,
  shortcut,
}: {
  actions: ReactNode;
  status: ReactNode;
  shortcut: ReactNode;
}) {
  const { t, i18n } = useTranslation();
  const [chapter, setChapter] = useState<Chapter>("effects");
  const [showPlay, setShowPlay] = useState(false);
  const chatter = i18n.resolvedLanguage === "ko" ? chatterKo : chatterEn;
  const posters = { effects: original, viewer: keyPoster, shape: shapePoster, keys: chatter };
  const copy = "onboarding.element.film";
  const title = t(`${copy}.${chapter}.title`);

  return (
    <section className="element-showcase-scroll" aria-labelledby="onboarding-title">
      <div className="element-showcase">
        <header className="element-showcase-heading">
          <div>
            <h1 id="onboarding-title" tabIndex={-1}>
              Element
            </h1>
            <p>{t("onboarding.element.intro")}</p>
          </div>
          <div className="element-showcase-actions">{actions}</div>
        </header>
        {status}
        <div className="element-screening">
          <div className="element-screening-media" id="element-screening-media">
            {chapter === "effects" &&
              (showPlay ? (
                <ElementFilmPlayer
                  key="original"
                  kind="original"
                  src={playClip}
                  poster={playPoster}
                  name={t(`${copy}.original`)}
                  startPlaying
                />
              ) : (
                <ElementComparison before={original} after={clean} />
              ))}
            {chapter === "viewer" && (
              <ElementFilmPlayer
                key="viewer"
                kind="viewer"
                src={keyClip}
                poster={keyPoster}
                name={title}
              />
            )}
            {chapter === "shape" && (
              <ElementFilmPlayer
                key="shape"
                kind="shape"
                src={shapeClip}
                poster={shapePoster}
                name={title}
              />
            )}
            {chapter === "keys" && (
              <div className="element-settings-shot">
                <img src={chatter} alt={t(`${copy}.keys.alt`)} />
              </div>
            )}
          </div>
          <div className="element-scene-notes" id="element-screening-notes">
            <h2>{title}</h2>
            <p>
              {t(
                chapter === "effects" && showPlay
                  ? `${copy}.originalHint`
                  : `${copy}.${chapter}.action`,
              )}
            </p>
            {chapter === "effects" && (
              <Button
                className="element-inspect-source"
                size="small"
                onClick={() => setShowPlay(!showPlay)}
              >
                <Icon name={showPlay ? "left" : "play"} size={16} />
                {t(showPlay ? `${copy}.compare` : `${copy}.original`)}
              </Button>
            )}
            <div className="element-scene-recipe">
              <h3>{t("onboarding.element.shortcut")}</h3>
              {shortcut}
              <p>{t(`${copy}.${chapter}.how`)}</p>
            </div>
          </div>
        </div>
        <fieldset className="element-contact-sheet" aria-label={t("onboarding.element.features")}>
          {chapters.map((key) => (
            <button
              type="button"
              key={key}
              aria-pressed={chapter === key}
              aria-controls="element-screening-media element-screening-notes"
              onClick={() => {
                if (chapter !== key) {
                  setShowPlay(false);
                  setChapter(key);
                }
              }}
            >
              <img src={posters[key]} alt="" />
              <span>{t(`${copy}.${key}.tab`)}</span>
            </button>
          ))}
        </fieldset>
      </div>
    </section>
  );
}
