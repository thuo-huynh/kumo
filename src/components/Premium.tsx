/** Premium's 256 kbps audio: the switch, and the sign-in it needs. */
import { useQuery, useQueryClient } from "@tanstack/react-query";
import { useState } from "react";
import { useTranslation } from "react-i18next";
import { api, toApiError, type PremiumStatus } from "../lib/api";
import { updateSettings, useSettings } from "../stores/settings";
import { toast } from "../stores/ui";
import { secondaryButton } from "./ui";

export function Premium() {
  const { t } = useTranslation();
  const client = useQueryClient();
  const on = useSettings((s) => s.maxQuality);
  const { data: status } = useQuery({ queryKey: ["premium"], queryFn: () => api.premiumStatus().catch(() => null) });
  const [waiting, setWaiting] = useState(false);

  const fail = (error: unknown) => {
    const { code, message } = toApiError(error);
    toast(`${t(`error.${code}`)} ${message}`, "error");
  };
  const change = async (call: () => Promise<PremiumStatus>) => {
    setWaiting(true);
    try {
      client.setQueryData(["premium"], await call());
    } catch (error) {
      fail(error);
    } finally {
      setWaiting(false);
    }
  };

  return (
    <div className="max-w-xl">
      <p className="mt-3 text-[13px] text-fg-secondary">{t("premium.about")}</p>
      <label className="mt-3 flex items-center gap-2">
        <input
          type="checkbox"
          className="accent-(--k-accent-base)"
          checked={on}
          onChange={(e) => void updateSettings({ maxQuality: e.target.checked }).catch(fail)}
        />
        {t("premium.maxQuality")}
      </label>
      {status && !status.supported && <p className="mt-3">{t("premium.needsWindows")}</p>}
      {status?.supported && (
        <>
          {status.signedIn && <p className="mt-3">{t("premium.signedIn")}</p>}
          {!status.signedIn && on && <p className="mt-3">{t("premium.needsSignIn")}</p>}
          <button
            type="button"
            className={`mt-3 ${secondaryButton}`}
            // Signing out stays possible while a sign-in waits.
            disabled={waiting && !status.signedIn}
            onClick={() => void change(status.signedIn ? api.premiumSignOut : api.premiumSignIn)}
          >
            {t(status.signedIn ? "premium.signOut" : "premium.signIn")}
          </button>
          {waiting && !status.signedIn && <p className="mt-2 text-[13px] text-fg-secondary">{t("premium.waiting")}</p>}
        </>
      )}
    </div>
  );
}
