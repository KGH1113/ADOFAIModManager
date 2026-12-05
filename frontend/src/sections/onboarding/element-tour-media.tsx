import { useEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import chatterEn from "@/assets/onboarding/element/chatter-en.png";
import chatterKo from "@/assets/onboarding/element/chatter-ko.png";
import after from "@/assets/onboarding/element/effects-off.webp";
import before from "@/assets/onboarding/element/effects-on.webp";
import accuracyDetail from "@/assets/onboarding/element/intro-deck/accuracy-detail.png";
import noteWindow from "@/assets/onboarding/element/intro-deck/element-note.webp";
import keyPhoto from "@/assets/onboarding/element/key-input.jpg";
import keyClip from "@/assets/onboarding/element/key-input.mp4";
import layoutPoster from "@/assets/onboarding/element/layout-intro.jpg";
import layoutClip from "@/assets/onboarding/element/layout-intro.mp4";
import gameplay from "@/assets/onboarding/element/showcase.jpg";
import { ElementComparison } from "@/components/onboarding/element-comparison";
import { usePageActive } from "@/hooks/shared/use-page-active";
import { Icon } from "@/shared/ui/icon";

export const tourTopics = ["overlay", "keys", "effects", "input"] as const;
export type TourTopic = (typeof tourTopics)[number];

function Clip({ src, poster, title }: { src: string; poster: string; title: string }) {
  const { t } = useTranslation();
  const video = useRef<HTMLVideoElement>(null);
  const visible = usePageActive(false);
  const [failed, setFailed] = useState(false);
  useEffect(() => {
    if (!visible && video.current && !video.current.paused) video.current.pause();
  }, [visible]);
  if (failed)
    return (
      <div className="tour-still">
        <img src={poster} alt={title} />
        <span className="tour-film-error" role="status">
          {t("onboarding.video.unavailable")}
        </span>
      </div>
    );
  return (
    <video
      ref={video}
      autoPlay
      muted
      playsInline
      controls
      preload="metadata"
      poster={poster}
      src={src}
      aria-label={title}
      onError={() => setFailed(true)}
    />
  );
}

export function ElementTourMedia({ topic }: { topic: TourTopic }) {
  const { t, i18n } = useTranslation();
  const [alternate, setAlternate] = useState(false);
  const text = (key: string) => t(`elementTour.${key}`);
  const switchable = topic === "overlay" || topic === "keys";
  return (
    <figure id="element-topic-preview" className={`tour-evidence evidence-${topic}`}>
      <div className="tour-frame">
        {topic === "overlay" &&
          (alternate ? (
            <Clip src={layoutClip} poster={layoutPoster} title={text("overlay.clip")} />
          ) : (
            <div className="tour-still tour-annotated-photo">
              <img src={gameplay} alt={text("overlay.alt")} />
              <div aria-hidden="true" className="tour-lens-source" />
              <div aria-hidden="true" className="tour-lens">
                <span>{text("overlay.detail")}</span>
                <img src={accuracyDetail} alt="" />
              </div>
            </div>
          ))}
        {topic === "keys" &&
          (alternate ? (
            <Clip src={keyClip} poster={keyPhoto} title={text("keys.clip")} />
          ) : (
            <div className="tour-note-shot">
              <img src={noteWindow} alt={text("keys.alt")} />
            </div>
          ))}
        {topic === "effects" && <ElementComparison before={before} after={after} />}
        {topic === "input" && (
          <div className="tour-input-evidence">
            <ol aria-label={text("input.sequence")}>
              {["press", "bounce", "count"].map((key, index) => (
                <li key={key}>
                  {index > 0 && <Icon name="right" size={18} />}
                  <div>
                    <span>{text(`input.${key}`)}</span>
                    <strong>{text(`input.${key}Value`)}</strong>
                  </div>
                </li>
              ))}
            </ol>
            <img
              src={i18n.resolvedLanguage === "ko" ? chatterKo : chatterEn}
              alt={text("input.alt")}
            />
          </div>
        )}
      </div>
      <figcaption className="tour-caption">
        <div>
          <strong>{text(`${topic}.term`)}</strong>
          <p>{text(`${topic}.explain`)}</p>
        </div>
        {switchable && (
          <button
            type="button"
            className="tour-film-switch"
            aria-pressed={alternate}
            onClick={() => setAlternate(!alternate)}
          >
            <Icon name={alternate ? "left" : "play"} size={15} />
            {text(`${topic}.${alternate ? "still" : "play"}`)}
          </button>
        )}
      </figcaption>
    </figure>
  );
}
