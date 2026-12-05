import { Dialog } from "radix-ui";
import { type ReactElement, useState } from "react";
import { useTranslation } from "react-i18next";
import {
  ElementFieldGuide,
  type ElementGuideTopic,
} from "@/components/onboarding/element-field-guide";
import { Button } from "@/shared/ui/button";
import { Icon } from "@/shared/ui/icon";
import "./element-guide-dialog.css";

export function ElementGuideDialog({
  topic,
  children,
}: {
  topic?: ElementGuideTopic;
  children?: ReactElement;
}) {
  const { t } = useTranslation();
  const [open, setOpen] = useState(false);
  return (
    <Dialog.Root open={open} onOpenChange={setOpen}>
      <Dialog.Trigger asChild>
        {children ?? (
          <Button size="small">
            <Icon name="info" size={16} />
            {t("elementGuide.open")}
          </Button>
        )}
      </Dialog.Trigger>
      <Dialog.Portal>
        <Dialog.Overlay className="dialog-overlay" />
        <Dialog.Content
          className="dialog-content mod-guide-dialog"
          aria-describedby={undefined}
          onKeyDown={(event) => {
            // Keep workspace navigation shortcuts inside this modal.
            if ((event.metaKey || event.ctrlKey) && /^[1-4,]$/.test(event.key)) {
              event.preventDefault();
              event.stopPropagation();
            }
          }}
        >
          <Dialog.Title className="sr-only">{t("elementGuide.title")}</Dialog.Title>
          <ElementFieldGuide initialTopic={topic} onBack={() => setOpen(false)} />
        </Dialog.Content>
      </Dialog.Portal>
    </Dialog.Root>
  );
}
