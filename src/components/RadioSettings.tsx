import { useTranslation } from "react-i18next";
import { toApiError } from "../lib/api";
import { radioApi } from "../lib/radio";
import { updateSettings, useSettings } from "../stores/settings";
import { toast } from "../stores/ui";
import { secondaryButton } from "./ui";

export function RadioSettings() {
  const { t } = useTranslation();
  const off = useSettings((s) => s.autoplayOff);
  const fail = (error: unknown) => toast(t(`error.${toApiError(error).code}`), "error");
  return (
    <div className="mt-3 max-w-xl">
      <label className="flex items-center gap-2">
        <input
          type="checkbox"
          className="accent-(--k-accent-base)"
          checked={!off}
          onChange={(e) => updateSettings({ autoplayOff: !e.target.checked }).catch(fail)}
        />
        {t("radio.autoplay")}
      </label>
      <button
        type="button"
        className={`mt-3 ${secondaryButton}`}
        onClick={() => radioApi.resetTaste().then(() => toast(t("radio.resetDone")), fail)}
      >
        {t("radio.resetTaste")}
      </button>
      <p className="mt-2 text-[13px] text-fg-secondary">{t("radio.resetHint")}</p>
    </div>
  );
}
