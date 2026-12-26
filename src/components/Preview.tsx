/** Among the notices: that what is heard now is a preview, and a way to stop it. */
import { useTranslation } from "react-i18next";
import SpeakerIcon from "../assets/icons/speaker.svg?react";
import StopIcon from "../assets/icons/stop.svg?react";
import { preview, usePreview } from "../player/preview";

export function PreviewNotice() {
  const { t } = useTranslation();
  const track = usePreview((s) => s.track);
  if (!track) return null;
  return (
    <div className="page-enter pointer-events-auto flex min-h-12 max-w-full items-center gap-3 rounded-[24px] bg-fg-primary py-2 pr-2.5 pl-5 text-[14px] font-semibold text-fg-inverse shadow-[0_12px_32px_rgba(0,0,0,.3)]">
      <SpeakerIcon aria-hidden className="size-[18px] shrink-0" />
      <span className="min-w-0 truncate">{t("preview.playing", { title: track.title })}</span>
      <button
        type="button"
        aria-label={t("preview.stop")}
        className="flex size-7 shrink-0 items-center justify-center rounded-full opacity-70 outline-current hover:opacity-100"
        onClick={preview.stop}
      >
        <StopIcon className="size-3.5" />
      </button>
    </div>
  );
}
