import { useQuery, useQueryClient } from "@tanstack/react-query";
import { useTranslation } from "react-i18next";
import { useApi } from "@/api/app-api-provider";
import { useManager } from "@/app/manager-provider";
import noteIcon from "@/assets/onboarding/element/note-icon.png";
import {
  type ElementNoteTab,
  elementNoteHand,
  elementNoteHandSlot,
  elementNoteKeyLabel,
  elementNoteKeyName,
  elementNoteKeysComplete,
  elementNoteKeysFrom,
  elementNoteLayout,
  elementNoteTabs,
} from "@/models/onboarding/element-note-keys";
import { Button } from "@/shared/ui/button";
import { Icon } from "@/shared/ui/icon";
import { type KeyBoard, KeyLayoutEditor } from "./key-layout-editor";

/** ElementNote's first-install hand viewers, keyed by ElementNote's key names. */
const elementNoteBoard: KeyBoard<ElementNoteTab, string> = {
  styles: elementNoteTabs,
  styleLabel: (tab) => tab.replace("hand-", "").toUpperCase(),
  layout: elementNoteLayout,
  hand: elementNoteHand,
  handSlot: elementNoteHandSlot,
  capture: elementNoteKeyName,
  label: elementNoteKeyLabel,
  complete: elementNoteKeysComplete,
};

/** Keys for ElementNote's key viewer, set like JRP's before the game ever starts. */
export function ElementNoteKeysStep({ next }: { next(): void }) {
  const { t } = useTranslation();
  const api = useApi();
  const cache = useQueryClient();
  const { locked } = useManager();
  const query = useQuery({
    queryKey: ["elementNoteKeys"],
    queryFn: async () => elementNoteKeysFrom(await api.elementNote.loadKeys()),
    retry: false,
  });
  return (
    <section className="jrp-keys-step" aria-labelledby="onboarding-title">
      <div className="keys-heading">
        <span className="guide-eyebrow keys-app">
          <img src={noteIcon} alt="" />
          ElementNote
        </span>
        <h1 id="onboarding-title" tabIndex={-1}>
          {t("onboarding.keys.title")}
        </h1>
        <p>{t("onboarding.keys.description")}</p>
      </div>
      {query.data ? (
        <KeyLayoutEditor
          key={JSON.stringify(query.data)}
          board={elementNoteBoard}
          initial={{ style: query.data.tab, layouts: query.data.layouts }}
          name="element-note-key-viewer"
          save={async (tab, keys) => {
            await api.elementNote.saveKeys(tab, keys);
            await cache.invalidateQueries({ queryKey: ["elementNoteKeys"] });
          }}
          next={next}
        />
      ) : (
        <div className="keys-unavailable" role="status">
          <Icon name={query.isFetching ? "loading" : "keyboard"} size={24} />
          <p>{t(query.isError ? "onboarding.keys.noteLoadFailed" : "onboarding.keys.loading")}</p>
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
