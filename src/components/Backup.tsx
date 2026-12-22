import { useQueryClient } from "@tanstack/react-query";
import { useRef } from "react";
import { useTranslation } from "react-i18next";
import { api, toApiError } from "../lib/api";
import { loadBlocks } from "../lib/blocks";
import { RESTORED } from "../lib/data";
import { loadSettings } from "../stores/settings";
import { toast } from "../stores/ui";
import { secondaryButton } from "./ui";

export function Backup() {
  const { t } = useTranslation();
  const client = useQueryClient();
  const file = useRef<HTMLInputElement>(null);
  const fail = (error: unknown) => toast(t(`error.${toApiError(error).code}`), "error");

  const restore = async (chosen: File | undefined) => {
    if (!chosen) return;
    try {
      await api.restoreBackup(new Uint8Array(await chosen.arrayBuffer()));
      await loadSettings();
      await loadBlocks();
      window.dispatchEvent(new Event(RESTORED));
      await client.invalidateQueries();
      toast(t("backup.restored"));
    } catch (error) {
      fail(error);
    }
  };

  return (
    <div className="mt-3">
      <p className="mb-2 max-w-xl text-[13px] text-fg-tertiary">{t("backup.hint")}</p>
      <div className="flex gap-2">
        <button
          type="button"
          className={secondaryButton}
          onClick={() => api.exportBackup().then((path) => toast(t("backup.saved", { path })), fail)}
        >
          {t("backup.export")}
        </button>
        <button type="button" className={secondaryButton} onClick={() => file.current?.click()}>
          {t("backup.restore")}
        </button>
        <input
          ref={file}
          type="file"
          accept=".db"
          aria-label={t("backup.restore")}
          className="hidden"
          onChange={(e) => {
            void restore(e.target.files?.[0]);
            e.target.value = "";
          }}
        />
      </div>
    </div>
  );
}
