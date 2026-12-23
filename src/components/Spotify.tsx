/** The Spotify account: signing in, and reading its library into an import. */
import { useQuery, useQueryClient } from "@tanstack/react-query";
import { useState } from "react";
import { useTranslation } from "react-i18next";
import { api, toApiError, type ImportJob, type SpotifyStatus } from "../lib/api";
import { toast } from "../stores/ui";
import { secondaryButton } from "./ui";

const KEY = ["spotify"];
const REASONS: Record<string, string> = {
  signed_out: "spotify.refused",
  invalid_input: "spotify.badCookie",
  parse: "spotify.changed",
};

export function Spotify({ onRead }: { onRead: (job: ImportJob) => void }) {
  const { t } = useTranslation();
  const client = useQueryClient();
  const { data: status } = useQuery({ queryKey: KEY, queryFn: () => api.spotifyStatus().catch(() => null) });
  const [busy, setBusy] = useState<"window" | "cookie" | "sync" | null>(null);
  const [cookie, setCookie] = useState("");

  const change = async (kind: "window" | "cookie", call: () => Promise<SpotifyStatus>) => {
    setBusy(kind);
    try {
      client.setQueryData(KEY, await call());
      setCookie("");
    } catch (error) {
      const { code } = toApiError(error);
      toast(t(REASONS[code] ?? `error.${code}`), "error");
    } finally {
      setBusy(null);
    }
  };

  const sync = async () => {
    setBusy("sync");
    try {
      const { job, skipped } = await api.spotifySync();
      if (skipped.length) toast(t("spotify.skipped", { names: skipped.join(", ") }), "error");
      onRead(job);
    } catch (error) {
      const { code } = toApiError(error);
      toast(t(code === "invalid_input" ? "spotify.size" : (REASONS[code] ?? `error.${code}`)), "error");
      // A session Spotify refused is gone.
      if (code === "signed_out") await client.invalidateQueries({ queryKey: KEY });
    } finally {
      setBusy(null);
    }
  };

  return (
    <div className="max-w-xl">
      <p className="mt-3 text-[13px] text-fg-tertiary">{t("spotify.about")}</p>
      {status && !status.supported && <p className="mt-3">{t("spotify.needsWindows")}</p>}
      {status?.supported && status.signedIn && (
        <>
          <p className="mt-3">{t("spotify.signedIn", { name: status.name })}</p>
          <div className="mt-3 flex gap-2">
            <button type="button" className={secondaryButton} disabled={!!busy} onClick={() => void sync()}>
              {t("spotify.sync")}
            </button>
            <button
              type="button"
              className={secondaryButton}
              disabled={!!busy}
              onClick={() => void change("cookie", api.spotifySignOut)}
            >
              {t("spotify.signOut")}
            </button>
          </div>
          {busy === "sync" && (
            <p role="status" className="mt-2 text-[13px] text-fg-tertiary">
              {t("spotify.syncing")}
            </p>
          )}
        </>
      )}
      {status?.supported && !status.signedIn && (
        <>
          <button
            type="button"
            className={`mt-3 ${secondaryButton}`}
            disabled={!!busy}
            onClick={() => void change("window", api.spotifySignIn)}
          >
            {t("spotify.signIn")}
          </button>
          {busy === "window" && <p className="mt-2 text-[13px] text-fg-tertiary">{t("spotify.waiting")}</p>}
          <details className="mt-3">
            <summary className="cursor-pointer text-[13px]">{t("spotify.orCookie")}</summary>
            <p className="mt-2 text-[13px] text-fg-tertiary">{t("spotify.cookieHint")}</p>
            <form
              className="mt-2 flex gap-2"
              onSubmit={(e) => {
                e.preventDefault();
                void change("cookie", () => api.spotifyUseCookie(cookie));
              }}
            >
              <input
                type="password"
                autoComplete="off"
                aria-label={t("spotify.cookie")}
                placeholder={t("spotify.cookie")}
                className="h-9 w-72 rounded-control border border-hairline-control bg-bg-base px-3 text-[13px]"
                value={cookie}
                onChange={(e) => setCookie(e.target.value)}
              />
              <button type="submit" className={secondaryButton} disabled={!!busy || !cookie.trim()}>
                {t("spotify.connect")}
              </button>
            </form>
          </details>
        </>
      )}
    </div>
  );
}
