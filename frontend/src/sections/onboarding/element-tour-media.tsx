import { useTranslation } from "react-i18next";
import noteIcon from "@/assets/onboarding/element/note-icon.png";
import { EffectComparison } from "@/components/onboarding/effect-comparison";
import { type PreviewKind, PreviewVideo } from "@/components/onboarding/preview-video";

export const tourTopics = ["overlay", "keys", "effects", "input", "settings"] as const;
export type TourTopic = (typeof tourTopics)[number];

/** Each topic plays its own recording; effect removal is compared on one still instead. */
const clips: Record<Exclude<TourTopic, "effects">, PreviewKind> = {
  overlay: "element/overlay",
  keys: "element/keys",
  input: "element/chatter",
  settings: "element/settings",
};

export function ElementShortcut() {
  const { t } = useTranslation();
  return (
    <span className="element-key-combo">
      <kbd>{t("onboarding.element.leftCtrl")}</kbd> + <kbd>F9</kbd>
    </span>
  );
}

export function ElementTourMedia({ topic }: { topic: TourTopic }) {
  const { t } = useTranslation();
  const text = (key: string) => t(`elementTour.${topic}.${key}`);
  return (
    <figure id="element-topic-preview" className={`tour-evidence evidence-${topic}`}>
      <div className="tour-frame">
        {topic === "effects" ? (
          <EffectComparison />
        ) : topic === "input" ? (
          // The clip puts the blocker off on the left half and on on the right.
          <div className="tour-split">
            <PreviewVideo key={topic} kind={clips[topic]} name={text("clip")} />
            <span>{text("off")}</span>
            <span>{text("on")}</span>
          </div>
        ) : (
          <PreviewVideo key={topic} kind={clips[topic]} name={text("clip")} />
        )}
      </div>
      <figcaption className="tour-caption">
        <strong>
          {topic === "keys" && <img className="tour-app-icon" src={noteIcon} alt="" />}
          {text("term")}
          {topic === "settings" && <ElementShortcut />}
        </strong>
        <p>{text("explain")}</p>
      </figcaption>
    </figure>
  );
}
