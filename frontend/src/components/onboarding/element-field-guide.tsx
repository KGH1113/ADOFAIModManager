import { type CSSProperties, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import clearedTrack from "@/assets/onboarding/element/effects-off.webp";
import noteSettings from "@/assets/onboarding/element/intro-deck/element-note.webp";
import settingsEn from "@/assets/onboarding/element/intro-deck/game-settings.jpg";
import settingsKo from "@/assets/onboarding/element/intro-deck/game-settings-ko.jpg";
import keyViewer from "@/assets/onboarding/element/viewer.jpg";
import { ElementPlacementReplay } from "@/components/onboarding/element-placement-replay";
import { Button } from "@/shared/ui/button";
import { Icon, type IconName } from "@/shared/ui/icon";
import "./element-field-guide.css";

const topics = {
  overlay: ["overlay-home", "add", "text", "value", "place"],
  keys: ["output", "toolbar", "view-toolbar", "play", "layout"],
  effects: ["effects-home", "preset", "restart"],
  input: ["input-home", "block", "exception"],
} as const;
export type ElementGuideTopic = keyof typeof topics;
const topicOrder = Object.keys(topics) as ElementGuideTopic[];
const icons: Record<ElementGuideTopic, IconName> = {
  overlay: "layout",
  keys: "keyboard",
  effects: "eye",
  input: "sliders",
};

// The game ships Korean and English UI. ElementNote also has a Chinese UI.
const captures = import.meta.glob<string>("/src/assets/onboarding/element/field-guide/*.webp", {
  eager: true,
  import: "default",
});
function captureLanguage(step: string, language: string) {
  if (language.startsWith("ko")) return "ko";
  if (step === "output" && language.startsWith("zh")) return "zh";
  return "en";
}
function screenshot(step: string, lang: string): string {
  if (step.endsWith("-home")) return lang === "ko" ? settingsKo : settingsEn;
  if (step === "layout") return noteSettings;
  if (step === "play") return keyViewer;
  if (step === "restart") return clearedTrack;
  const file = step === "add" ? "toolbar" : step;
  return captures[`/src/assets/onboarding/element/field-guide/${file}-${lang}.webp`];
}

// Bounds are measured in pixels in the original localized capture.
function photoArea(
  imageWidth: number,
  imageHeight: number,
  x: number,
  y: number,
  width: number,
  height: number,
) {
  return {
    frame: { "--photo-ratio": imageWidth / imageHeight } as CSSProperties,
    button: {
      left: `${(100 * x) / imageWidth}%`,
      top: `${(100 * y) / imageHeight}%`,
      width: `${(100 * width) / imageWidth}%`,
      height: `${(100 * height) / imageHeight}%`,
    },
  };
}
function practiceTarget(step: string, lang: string) {
  switch (step) {
    case "overlay-home":
      return lang === "ko"
        ? photoArea(820, 496, 35, 85, 367, 165)
        : photoArea(860, 484, 157, 122, 267, 129);
    case "effects-home":
      return lang === "ko"
        ? photoArea(820, 496, 35, 266, 367, 165)
        : photoArea(860, 484, 157, 260, 267, 129);
    case "input-home":
      return lang === "ko"
        ? photoArea(820, 496, 417, 85, 367, 165)
        : photoArea(860, 484, 433, 122, 267, 129);
    case "text":
      return photoArea(386, 96, 14, 13, 360, 82);
    case "value":
      return photoArea(lang === "ko" ? 368 : 389, 109, 7, 31, lang === "ko" ? 115 : 133, 34);
    case "add":
    case "toolbar":
      return photoArea(630, 98, 251, 48, 94, 28);
    case "view-toolbar":
      return photoArea(630, 144, 545, 63, 73, 26);
    case "preset":
      // The pencil at the right of the preset opens an editor.
      return photoArea(lang === "ko" ? 478 : 644, 264, 26, 86, 135, 37);
    default:
      return undefined;
  }
}

const bookmarkKey = "amm.element-field-guide.v1";
interface Bookmark {
  topic: ElementGuideTopic;
  steps: Record<ElementGuideTopic, number>;
}
function restore(initialTopic?: ElementGuideTopic): Bookmark {
  const saved: Bookmark = {
    topic: initialTopic ?? "overlay",
    steps: { overlay: 0, keys: 0, effects: 0, input: 0 },
  };
  try {
    const data = JSON.parse(localStorage.getItem(bookmarkKey) ?? "null");
    if (!initialTopic && topicOrder.includes(data?.topic)) saved.topic = data.topic;
    for (const topic of topicOrder) {
      const position = data?.steps?.[topic];
      if (Number.isInteger(position) && position >= 0 && position < topics[topic].length) {
        saved.steps[topic] = position;
      }
    }
  } catch {
    // The guide also works when storage is unavailable.
  }
  return saved;
}

export function ElementFieldGuide({
  initialTopic,
  onBack,
}: {
  initialTopic?: ElementGuideTopic;
  onBack?: () => void;
}) {
  const { t, i18n } = useTranslation();
  const [bookmark, setBookmark] = useState(() => restore(initialTopic));
  const heading = useRef<HTMLHeadingElement>(null);
  const scrollPane = useRef<HTMLDivElement>(null);
  const { topic, steps } = bookmark;
  const position = steps[topic];
  const route = topics[topic];
  const step = route[position];
  const lang = captureLanguage(step, i18n.resolvedLanguage ?? i18n.language);
  const target = practiceTarget(step, lang);
  const nextTopic = topicOrder[topicOrder.indexOf(topic) + 1];
  const label = (key: string) => t(`elementGuide.${key}`);
  const practice = target ? t("elementGuide.practice", { button: label(`button.${step}`) }) : "";
  const photo = step !== "place" && (
    <img key={step} src={screenshot(step, lang)} alt={label(`${step}.alt`)} />
  );
  function open(destination: ElementGuideTopic, index = steps[destination]) {
    const next = { topic: destination, steps: { ...steps, [destination]: index } };
    setBookmark(next);
    try {
      localStorage.setItem(bookmarkKey, JSON.stringify(next));
    } catch {
      // Reading and navigation are independent of bookmarking.
    }
    scrollPane.current?.scrollTo?.(0, 0);
    heading.current?.focus({ preventScroll: true });
  }
  return (
    <section className="element-field-guide" aria-label={label("title")}>
      <header className="field-guide-header">
        {onBack && (
          <Button variant="ghost" size="icon" aria-label={label("back")} onClick={onBack}>
            <Icon name="left" size={18} />
          </Button>
        )}
        <h2>{label("title")}</h2>
      </header>
      <div className="field-guide-layout">
        <nav className="field-guide-topics" aria-label={label("topics")}>
          {topicOrder.map((item) => (
            <button
              type="button"
              key={item}
              aria-current={item === topic ? "page" : undefined}
              onClick={() => open(item)}
            >
              <Icon name={icons[item]} size={18} />
              <span>{label(`topic.${item}`)}</span>
            </button>
          ))}
        </nav>
        <div className="field-guide-reader">
          <div className="field-guide-sheet" ref={scrollPane}>
            <div className="field-guide-caption" aria-live="polite" aria-atomic="true">
              <div className="field-guide-step-count">
                {t("elementGuide.step", { current: position + 1, total: route.length })}
              </div>
              <h3 ref={heading} tabIndex={-1}>
                {label(`${step}.title`)}
              </h3>
              <p>{label(`${step}.body`)}</p>
            </div>
            {step === "place" ? (
              <ElementPlacementReplay />
            ) : (
              <figure className="field-guide-example">
                {target && <figcaption className="field-guide-hint">{practice}</figcaption>}
                <div className="field-guide-photo">
                  {target ? (
                    <div className="field-guide-image-bounds" style={target.frame}>
                      {photo}
                      <button
                        type="button"
                        className="field-guide-photo-target"
                        aria-label={practice}
                        style={target.button}
                        onClick={() => open(topic, position + 1)}
                      />
                    </div>
                  ) : (
                    photo
                  )}
                </div>
              </figure>
            )}
          </div>
          <footer className="field-guide-controls">
            <nav className="field-guide-pages" aria-label={label("steps")}>
              {route.map((name, index) => (
                <button
                  type="button"
                  key={name}
                  aria-current={index === position ? "step" : undefined}
                  aria-label={t("elementGuide.go", {
                    number: index + 1,
                    name: label(`${name}.title`),
                  })}
                  title={label(`${name}.title`)}
                  onClick={() => open(topic, index)}
                >
                  {index + 1}
                </button>
              ))}
            </nav>
            <div className="field-guide-arrows">
              {position > 0 && (
                <Button variant="ghost" size="small" onClick={() => open(topic, position - 1)}>
                  {label("previous")}
                </Button>
              )}
              {position + 1 < route.length ? (
                <Button size="small" onClick={() => open(topic, position + 1)}>
                  {label("next")}
                  <Icon name="right" size={15} />
                </Button>
              ) : onBack ? (
                <Button size="small" onClick={onBack}>
                  {label("done")}
                  <Icon name="check" size={15} />
                </Button>
              ) : nextTopic ? (
                <Button size="small" onClick={() => open(nextTopic)}>
                  {label("nextTopic")}
                  <Icon name="right" size={15} />
                </Button>
              ) : (
                <Button size="small" onClick={() => open(topic, 0)}>
                  {label("restartTopic")}
                </Button>
              )}
            </div>
          </footer>
        </div>
      </div>
    </section>
  );
}
