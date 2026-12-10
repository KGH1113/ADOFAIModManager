import { useIsPresent } from "motion/react";
import { useEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { useManager } from "@/app/manager-provider";
import { type KeyViewerStyle, keySlotGuide } from "@/models/onboarding/key-bindings";
import { Button } from "@/shared/ui/button";
import { Icon } from "@/shared/ui/icon";
import { runOperation } from "@/state/operations/operations-store";
import { FingerHands } from "./finger-hands";

export interface BoardKey {
  slot: number;
  x: number;
  y: number;
  width: number;
  height: number;
}

/**
 * One key viewer app's layouts and key names. JRP and ElementNote both fill
 * this in, so they share one editor: pick a layout, click a key, press a key.
 */
export interface KeyBoard<S extends string | number, K> {
  styles: readonly S[];
  styleLabel(style: S): string;
  layout(style: S): { width: number; height: number; keys: readonly BoardKey[] };
  /** The hand layout, and slot in it, whose finger presses a key of this board. */
  hand(style: S): KeyViewerStyle;
  handSlot(style: S, slot: number): number;
  capture(code: string, platform: string): K | null;
  label(key: K): string;
  complete(style: S, keys: readonly K[]): boolean;
}

/**
 * Unsaved choices by editor name. Going back a step unmounts the editor, so coming forward
 * again starts from these instead of the saved layout. A draft only applies to the saved
 * layout it started from, and saving drops it.
 */
const drafts = new Map<string, { base: string; style: unknown; layouts: unknown }>();

export function KeyLayoutEditor<S extends string | number, K>({
  board,
  initial,
  name,
  save,
  next,
}: {
  board: KeyBoard<S, K>;
  initial: { style: S; layouts: Record<S, readonly K[]> };
  /** Form name for the layout radio group. */
  name: string;
  save(style: S, keys: K[]): Promise<void>;
  next(): void;
}) {
  const { t } = useTranslation();
  const { game, locked } = useManager();
  const present = useIsPresent();
  const root = useRef<HTMLDivElement>(null);
  const [base] = useState(() => JSON.stringify(initial));
  const [draft] = useState(() => {
    const saved = drafts.get(name);
    return saved?.base === base ? (saved as { style: S; layouts: Record<S, K[]> }) : null;
  });
  const [layouts, setLayouts] = useState(
    () =>
      Object.fromEntries(
        board.styles.map((style) => [
          style,
          [...(draft?.layouts[style] ?? initial.layouts[style])],
        ]),
      ) as Record<S, K[]>,
  );
  const [style, setStyle] = useState(draft?.style ?? initial.style);
  useEffect(() => {
    drafts.set(name, { base, style, layouts });
  }, [name, base, style, layouts]);
  const keys = layouts[style];
  const layout = board.layout(style);
  const hand = board.hand(style);
  const [active, setActive] = useState<number | null>(null);
  const [hovered, setHovered] = useState<number | null>(null);
  const [message, setMessage] = useState<{ key: string; name?: string } | null>(null);
  const [saveFailed, setSaveFailed] = useState(false);
  const disabled = locked || !!game.data?.gameRunning;
  const activeSlot = present && !disabled ? active : null;
  const hoveredSlot = present && !disabled ? hovered : null;
  const platform = game.runtime?.platform ?? "macos";

  useEffect(() => {
    if (activeSlot === null) return;
    const cancel = () => {
      setActive(null);
      setMessage(null);
    };
    const outside = (event: PointerEvent) => {
      if (
        !root.current?.contains(event.target as Node) ||
        !(event.target as Element).closest("[data-key-slot]")
      )
        cancel();
    };
    const capture = (event: KeyboardEvent) => {
      event.preventDefault();
      event.stopPropagation();
      if (event.repeat) return;
      if (event.code === "Escape") {
        cancel();
        setMessage(null);
        return;
      }
      const key = board.capture(event.code, platform);
      if (key === null) {
        setMessage({ key: "onboarding.keys.unsupported" });
        return;
      }
      setLayouts((values) => ({
        ...values,
        [style]: values[style].map((value, index) => (index === activeSlot ? key : value)),
      }));
      setActive(null);
      setMessage({ key: "onboarding.keys.assigned", name: board.label(key) });
      setSaveFailed(false);
    };
    window.addEventListener("keydown", capture, true);
    window.addEventListener("blur", cancel);
    document.addEventListener("pointerdown", outside);
    return () => {
      window.removeEventListener("keydown", capture, true);
      window.removeEventListener("blur", cancel);
      document.removeEventListener("pointerdown", outside);
    };
  }, [activeSlot, board, platform, style]);

  // A mutation/OS focus change ends capture instead of leaving a finger depressed.
  useEffect(() => {
    if (disabled || !present) {
      setActive(null);
      setHovered(null);
    }
  }, [disabled, present]);

  const handSlot = (index: number | null) => (index === null ? null : board.handSlot(style, index));
  const partName = (index: number) =>
    t(`onboarding.keys.finger.${keySlotGuide(hand, board.handSlot(style, index)).label}`, {
      number: index - 15,
    });
  const finger = activeSlot === null ? null : partName(activeSlot);
  const complete = board.complete(style, keys);
  const chooseStyle = (value: S) => {
    setStyle(value);
    setActive(null);
    setHovered(null);
    setMessage(null);
    setSaveFailed(false);
  };
  const submit = () => {
    setActive(null);
    setSaveFailed(false);
    void runOperation("onboarding.keys.saving", async () => {
      try {
        await save(style, keys);
        drafts.delete(name);
        next();
      } catch {
        setSaveFailed(true);
        throw new Error("onboarding.keys.saveFailed");
      }
    });
  };

  const keyBox = ({ slot: index, x, y, width, height }: BoardKey) => {
    const guide = keySlotGuide(hand, board.handSlot(style, index));
    const name = board.label(keys[index]);
    return (
      <button
        key={index}
        type="button"
        className={`key-viewer-key${activeSlot === index ? " is-listening" : ""}`}
        style={{
          left: `${(x / layout.width) * 100}%`,
          top: `${(y / layout.height) * 100}%`,
          width: `${(width / layout.width) * 100}%`,
          height: `${(height / layout.height) * 100}%`,
        }}
        data-key-slot={index}
        data-key-kind={guide.finger !== null ? "finger" : guide.hand !== null ? "edge" : "free"}
        aria-pressed={activeSlot === index}
        aria-label={t("onboarding.keys.keyLabel", { finger: partName(index), name })}
        disabled={disabled}
        onMouseEnter={() => setHovered(index)}
        onMouseLeave={() => setHovered(null)}
        onClick={() => {
          setActive(index);
          setMessage(null);
        }}
      >
        <span className={`key-viewer-key-name${name.length > 7 ? " is-long" : ""}`}>{name}</span>
        <span className="key-viewer-key-state" aria-hidden="true" />
      </button>
    );
  };

  // Keys are 50 units tall in JRP; scale every board so its keys match that size.
  const unit = layout.keys[0]?.height ?? 50;
  return (
    <div ref={root} className="key-viewer-editor">
      <fieldset className="key-viewer-styles">
        <legend>{t("onboarding.keys.style")}</legend>
        <div>
          {board.styles.map((value) => (
            <label key={value}>
              <input
                type="radio"
                name={name}
                value={value}
                checked={style === value}
                disabled={disabled}
                onChange={() => chooseStyle(value)}
              />
              <span>{board.styleLabel(value)}</span>
            </label>
          ))}
        </div>
      </fieldset>
      <div className="key-viewer-preview">
        <fieldset
          className="key-viewer-layout"
          aria-label={t("onboarding.keys.layout", { name: board.styleLabel(style) })}
          style={{
            aspectRatio: `${layout.width} / ${layout.height}`,
            width: `min(100%, calc(var(--key-size) * ${layout.width / unit}), ${(layout.width / layout.height) * 100}cqh)`,
          }}
        >
          {layout.keys.map(keyBox)}
        </fieldset>
      </div>
      <FingerHands
        style={hand}
        activeSlot={handSlot(activeSlot)}
        hoveredSlot={handSlot(hoveredSlot)}
      />
      <footer className="key-viewer-actions">
        <div className="key-viewer-editor-options">
          <div className="key-capture-status" role="status" aria-live="polite">
            {(message || activeSlot !== null) && (
              <p>
                {message
                  ? t(message.key, { name: message.name })
                  : t("onboarding.keys.listening", { finger })}
              </p>
            )}
            {activeSlot !== null && (
              <Button
                variant="ghost"
                size="small"
                onClick={() => {
                  setActive(null);
                  setMessage(null);
                }}
              >
                {t("common.cancel")}
                <kbd>Esc</kbd>
              </Button>
            )}
          </div>
          {game.data?.gameRunning && (
            <p className="inline-warning">{t("onboarding.umm.quitGame")}</p>
          )}
          {saveFailed && (
            <p className="inline-warning" role="alert">
              {t("onboarding.keys.saveFailed")}
            </p>
          )}
        </div>
        <div className="key-viewer-action-buttons">
          <Button
            variant="ghost"
            disabled={locked}
            onClick={() => {
              setActive(null);
              next();
            }}
          >
            {t("onboarding.skip")}
          </Button>
          <Button
            variant="primary"
            pending={locked}
            disabled={disabled || !complete}
            onClick={submit}
          >
            {t("onboarding.keys.save")}
            <Icon name="right" />
          </Button>
        </div>
      </footer>
    </div>
  );
}
