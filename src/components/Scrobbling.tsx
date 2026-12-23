/** The ListenBrainz account listens are sent to. */
import { useQuery, useQueryClient } from "@tanstack/react-query";
import { useState } from "react";
import { useTranslation } from "react-i18next";
import { api, toApiError, type ScrobbleStatus } from "../lib/api";
import { toast } from "../stores/ui";
import { secondaryButton } from "./ui";

export function Scrobbling() {
  const { t } = useTranslation();
  const client = useQueryClient();
  const { data: status } = useQuery({ queryKey: ["scrobble"], queryFn: () => api.scrobbleStatus().catch(() => null) });
  const [token, setToken] = useState("");
  const [busy, setBusy] = useState(false);

  const change = async (call: () => Promise<ScrobbleStatus>) => {
    setBusy(true);
    try {
      client.setQueryData(["scrobble"], await call());
      setToken("");
    } catch (error) {
      const { code, message } = toApiError(error);
      toast(`${t(`error.${code}`)} ${message}`, "error");
    } finally {
      setBusy(false);
    }
  };

  return (
    <div className="mt-3 max-w-xl">
      <p className="text-[13px] text-fg-tertiary">{t("scrobble.about")}</p>
      {status && !status.supported && <p className="mt-3">{t("scrobble.needsWindows")}</p>}
      {status?.supported && status.userName === null && (
        <form
          className="mt-3 flex gap-2"
          onSubmit={(e) => {
            e.preventDefault();
            void change(() => api.scrobbleSignIn(token));
          }}
        >
          <input
            type="password"
            autoComplete="off"
            aria-label={t("scrobble.token")}
            placeholder={t("scrobble.token")}
            className="h-9 w-80 rounded-control border border-hairline-control bg-bg-base px-3 text-[13px]"
            value={token}
            onChange={(e) => setToken(e.target.value)}
          />
          <button type="submit" className={secondaryButton} disabled={busy || !token.trim()}>
            {t("scrobble.connect")}
          </button>
        </form>
      )}
      {status && status.userName !== null && (
        <>
          <p className="mt-3">{t("scrobble.connected", { name: status.userName })}</p>
          {status.refused && <p role="alert" className="mt-2">{t("scrobble.refused")}</p>}
          {status.waiting > 0 && <p className="mt-2 text-[13px]">{t("scrobble.waiting", { count: status.waiting })}</p>}
          <button type="button" className={`mt-3 ${secondaryButton}`} disabled={busy} onClick={() => void change(api.scrobbleSignOut)}>
            {t("scrobble.disconnect")}
          </button>
        </>
      )}
    </div>
  );
}
