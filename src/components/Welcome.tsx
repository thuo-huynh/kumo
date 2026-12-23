import { Dialog } from "radix-ui";
import { useTranslation } from "react-i18next";
import { useNavigate } from "react-router";
import hero from "../assets/hero.jpg";
import DownloadIcon from "../assets/icons/download.svg?react";
import PlayIcon from "../assets/icons/play.svg?react";
import { updateSettings, useSettings } from "../stores/settings";
import { Logo } from "./Logo";
import { primaryButton, secondaryButton, Segmented } from "./ui";

const done = () => void updateSettings({ welcomed: true });

/** First launch only: a language, and where to begin. It starts under the title bar, so the window can still be moved. */
export function Welcome() {
  const { t } = useTranslation();
  const navigate = useNavigate();
  const { welcomed, language, theme } = useSettings();
  return (
    <Dialog.Root open={!welcomed} onOpenChange={(open) => !open && done()}>
      <Dialog.Portal>
        <Dialog.Content
          className="fixed inset-x-0 top-[50px] bottom-0 z-40 flex flex-col justify-end overflow-y-auto bg-bg-base outline-none"
          onInteractOutside={(e) => e.preventDefault()}
        >
          <img
            src={hero}
            alt=""
            className="pointer-events-none absolute top-0 right-0 max-[819px]:opacity-25 h-[68%] w-[58%] object-cover [mask-composite:intersect] [mask-image:linear-gradient(90deg,transparent,#000_55%),linear-gradient(#000_70%,transparent)]"
          />
          <div className="relative flex flex-col gap-8 p-[clamp(28px,5vw,80px)]">
            <Logo className="h-14 self-start" />
            <Dialog.Title className="max-w-[10em] font-display text-[clamp(46px,7.6vw,108px)] leading-[1.02] font-extrabold tracking-[-0.055em] text-balance">
              {t("welcomePage.title")}
            </Dialog.Title>
            <div className="flex flex-wrap items-center gap-x-6 gap-y-5 border-t border-hairline-control pt-6">
              <Dialog.Description asChild>
                <div className="min-w-60 flex-1">
                  <p className="text-[17px] font-semibold">{t("welcomePage.body")}</p>
                  <p className="text-fg-secondary">{t("welcomePage.local")}</p>
                </div>
              </Dialog.Description>
              <Segmented
                label={t("settings.language")}
                value={language}
                options={[
                  ["vi", "Tiếng Việt"],
                  ["en", "English"],
                ]}
                onChange={(value) => void updateSettings({ language: value })}
              />
              <Segmented
                label={t("settings.theme")}
                value={theme}
                options={(["dark", "light", "system"] as const).map((value) => [value, t(`settings.${value}`)] as const)}
                onChange={(value) => void updateSettings({ theme: value })}
              />
              <button
                type="button"
                className={secondaryButton}
                onClick={() => {
                  done();
                  navigate("/library/import");
                }}
              >
                <DownloadIcon className="size-[18px]" />
                {t("welcomePage.bring")}
              </button>
              <button type="button" className={primaryButton} onClick={done}>
                <PlayIcon className="size-4" />
                {t("welcomePage.start")}
              </button>
            </div>
          </div>
        </Dialog.Content>
      </Dialog.Portal>
    </Dialog.Root>
  );
}
