import { useState } from "react";
import { useTranslation } from "react-i18next";
import chatterEn from "@/assets/onboarding/element/chatter-en.png";
import chatterKo from "@/assets/onboarding/element/chatter-ko.png";
import effectsPoster from "@/assets/onboarding/element/effects.jpg";
import effectsClip from "@/assets/onboarding/element/effects.mp4";
import overlayPoster from "@/assets/onboarding/element/overlay.jpg";
import overlayClip from "@/assets/onboarding/element/overlay.mp4";
import viewerPoster from "@/assets/onboarding/element/viewer.jpg";
import viewerClip from "@/assets/onboarding/element/viewer.mp4";
import "./element-guide-preview.css";

// Excerpts from Element's own silent recordings in docs/media/showcase:
// Overlay.mp4, Effects.mp4 and ElementNote.mp4. The chatter stills are crops
// of its Korean and English in-game settings renders in build/ui-preview.
const recordings = {
  overlay: { clip: overlayClip, poster: overlayPoster },
  effects: { clip: effectsClip, poster: effectsPoster },
  viewer: { clip: viewerClip, poster: viewerPoster },
};
export type ElementMediaFeature = keyof typeof recordings | "keys";

function Recording({ feature }: { feature: keyof typeof recordings }) {
  const { t } = useTranslation();
  const [failed, setFailed] = useState(false);
  const { clip, poster } = recordings[feature];
  const name = t(`onboarding.element.${feature}`);
  return failed ? (
    <>
      <img src={poster} alt={name} />
      <p role="status">{t("onboarding.video.unavailable")}</p>
    </>
  ) : (
    <video
      aria-label={name}
      src={clip}
      poster={poster}
      controls
      muted
      playsInline
      preload="metadata"
      onError={() => setFailed(true)}
    />
  );
}

export function ElementFeatureMedia({ feature }: { feature: ElementMediaFeature }) {
  const { t, i18n } = useTranslation();
  return (
    <div className="element-feature-media">
      {feature === "keys" ? (
        <img
          className="element-chatter-setting"
          src={i18n.resolvedLanguage === "ko" ? chatterKo : chatterEn}
          alt={t("onboarding.element.keys")}
        />
      ) : (
        <Recording key={feature} feature={feature} />
      )}
    </div>
  );
}
