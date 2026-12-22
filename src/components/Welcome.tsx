import { Dialog } from "radix-ui";
import { useTranslation } from "react-i18next";
import { updateSettings, useSettings } from "../stores/settings";
import { dialogContent, dialogOverlay, primaryButton, secondaryButton } from "./ui";

const done = () => void updateSettings({ welcomed: true });

/** First launch only: language and Theme. */
export function Welcome() {
  const { t } = useTranslation();
  const { welcomed, language, theme } = useSettings();
  const choice = `${secondaryButton} aria-pressed:border-accent aria-pressed:bg-accent-tint`;
  return (
    <Dialog.Root open={!welcomed} onOpenChange={(open) => !open && done()}>
      <Dialog.Portal>
        <Dialog.Overlay className={dialogOverlay} />
        <Dialog.Content className={dialogContent}>
          <Dialog.Title className="font-display text-[22px] font-bold">{t("welcome.title")}</Dialog.Title>
          <Dialog.Description className="mt-1 text-fg-secondary">{t("welcome.body")}</Dialog.Description>
          <div role="group" aria-label={t("settings.language")} className="mt-4 flex gap-2">
            {(["vi", "en"] as const).map((value) => (
              <button
                key={value}
                type="button"
                aria-pressed={language === value}
                className={choice}
                onClick={() => void updateSettings({ language: value })}
              >
                {value === "vi" ? "Tiếng Việt" : "English"}
              </button>
            ))}
          </div>
          <div role="group" aria-label={t("settings.theme")} className="mt-3 flex gap-2">
            {(["dark", "light", "system"] as const).map((value) => (
              <button
                key={value}
                type="button"
                aria-pressed={theme === value}
                className={choice}
                onClick={() => void updateSettings({ theme: value })}
              >
                {t(`settings.${value}`)}
              </button>
            ))}
          </div>
          <button type="button" className={`mt-5 ${primaryButton}`} onClick={done}>
            {t("welcome.start")}
          </button>
        </Dialog.Content>
      </Dialog.Portal>
    </Dialog.Root>
  );
}
