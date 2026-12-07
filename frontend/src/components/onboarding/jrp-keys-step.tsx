import { useQuery, useQueryClient } from "@tanstack/react-query";
import { useTranslation } from "react-i18next";
import { useApi } from "@/api/app-api-provider";
import { useManager } from "@/app/manager-provider";
import {
  type KeyViewerStyle,
  keyLabel,
  keyLayoutComplete,
  keyViewerStyles,
  toUnityKey,
} from "@/models/onboarding/key-bindings";
import { keyViewerLayouts } from "@/models/onboarding/key-viewer-layout";
import { Button } from "@/shared/ui/button";
import { Icon } from "@/shared/ui/icon";
import { type KeyBoard, KeyLayoutEditor } from "./key-layout-editor";

/** JRP's Key4–Key16 viewers, keyed by Unity key codes. All keys are 50 units tall. */
const jrpBoard: KeyBoard<KeyViewerStyle, number> = {
  styles: keyViewerStyles,
  styleLabel: (style) => `Key${style}`,
  layout: (style) => ({
    ...keyViewerLayouts[style],
    keys: keyViewerLayouts[style].keys.map((key) => ({ ...key, height: 50 })),
  }),
  hand: (style) => style,
  handSlot: (_style, slot) => slot,
  capture: toUnityKey,
  label: keyLabel,
  complete: keyLayoutComplete,
};

export function JrpKeysStep({ next }: { next(): void }) {
  const { t } = useTranslation();
  const api = useApi();
  const cache = useQueryClient();
  const { game, locked } = useManager();
  const path = game.path;
  const query = useQuery({
    queryKey: ["jrpKeys", path],
    queryFn: () => api.mods.loadJrpKeys(path as string),
    enabled: !!path,
    retry: false,
  });
  return (
    <section className="jrp-keys-step" aria-labelledby="onboarding-title">
      <div className="keys-heading">
        <span className="guide-eyebrow">JipperResourcePack</span>
        <h1 id="onboarding-title" tabIndex={-1}>
          {t("onboarding.keys.title")}
        </h1>
        <p>{t("onboarding.keys.description")}</p>
      </div>
      {query.data && path ? (
        <KeyLayoutEditor
          key={`${path}:${query.data.style}:${JSON.stringify(query.data.layouts)}`}
          board={jrpBoard}
          initial={query.data}
          name="jrp-key-viewer-style"
          save={async (style, keys) => {
            cache.setQueryData(["jrpKeys", path], await api.mods.saveJrpKeys(path, keys, style));
          }}
          next={next}
        />
      ) : (
        <div className="keys-unavailable" role="status">
          <Icon name={query.isFetching ? "loading" : "keyboard"} size={24} />
          <p>{t(query.isError ? "onboarding.keys.loadFailed" : "onboarding.keys.loading")}</p>
          {query.isError && (
            <Button disabled={locked} onClick={() => void query.refetch()}>
              {t("onboarding.keys.retry")}
            </Button>
          )}
          <Button variant="ghost" disabled={locked} onClick={next}>
            {t("onboarding.skip")}
          </Button>
        </div>
      )}
    </section>
  );
}
