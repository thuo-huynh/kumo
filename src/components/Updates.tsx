import { useState } from "react";
import { useTranslation } from "react-i18next";
import { api, toApiError } from "../lib/api";
import { toast } from "../stores/ui";
import { primaryButton, secondaryButton } from "./ui";

export function Updates() {
  const { t } = useTranslation();
  const [version, setVersion] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);

  const run = async (work: () => Promise<void>) => {
    setBusy(true);
    try {
      await work();
    } catch (error) {
      toast(t(`error.${toApiError(error).code}`), "error");
    } finally {
      setBusy(false);
    }
  };
  const check = () =>
    run(async () => {
      const found = await api.checkUpdate();
      setVersion(found?.version ?? null);
      if (!found) toast(t("update.none"));
    });

  return (
    <div className="my-3 flex items-center gap-3">
      <button type="button" className={secondaryButton} disabled={busy} onClick={() => void check()}>
        {t("update.check")}
      </button>
      {version && (
        <>
          <span>{t("update.available", { version })}</span>
          <button type="button" className={primaryButton} disabled={busy} onClick={() => void run(api.installUpdate)}>
            {t("update.install")}
          </button>
        </>
      )}
    </div>
  );
}
