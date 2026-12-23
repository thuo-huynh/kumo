/** The Spotify account: signing in, and how the sync that runs by itself is doing. */
import { useQuery, useQueryClient } from "@tanstack/react-query";
import { useState } from "react";
import { useTranslation } from "react-i18next";
import { api, toApiError, type SpotifyStatus } from "../lib/api";
import { toast } from "../stores/ui";
import { secondaryButton } from "./ui";

const KEY = ["spotify"];
const REASONS: Record<string, string> = {
  signed_out: "spotify.refused",
  invalid_input: "spotify.badCookie",
  parse: "spotify.changed",
};

export function Spotify() {
  const { t, i18n } = useTranslation();
  const client = useQueryClient();
  const { data: status } = useQuery({
    queryKey: KEY,
    queryFn: () => api.spotifyStatus().catch(() => null),
    staleTime: 0,
    refetchInterval: ({ state }) => (state.data?.sync.running ? 2000 : 30_000),
  });
  const sync = status?.sync;
  const [busy, setBusy] = useState<"window" | "other" | null>(null);
  const [cookie, setCookie] = useState("");

  const change = async (kind: "window" | "other", call: () => Promise<SpotifyStatus>) => {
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

  return (
    <div className="max-w-xl">
      <p className="mt-3 text-[13px] text-fg-tertiary">{t("spotify.about")}</p>
      {status && !status.supported && <p className="mt-3">{t("spotify.needsWindows")}</p>}
      {status?.supported && status.signedIn && (
        <>
          <p className="mt-3">{t("spotify.signedIn", { name: status.name })}</p>
          <div className="mt-3 flex gap-2">
            <button
              type="button"
              className={secondaryButton}
              disabled={!!busy || sync?.running}
              onClick={() => void change("other", api.spotifySync)}
            >
              {t("spotify.sync")}
            </button>
            <button
              type="button"
              className={secondaryButton}
              disabled={!!busy}
              onClick={() => void change("other", api.spotifySignOut)}
            >
              {t("spotify.signOut")}
            </button>
          </div>
          <p role="status" className="mt-2 text-[13px] text-fg-tertiary">
            {sync?.running && sync.total === null && t("spotify.reading")}
            {sync?.running && sync.total !== null && t("spotify.matching", { done: sync.done, total: sync.total })}
            {!sync?.running &&
              sync?.syncedAt &&
              !sync.error &&
              t("spotify.synced", {
                at: new Date(sync.syncedAt).toLocaleTimeString(i18n.language, { timeStyle: "short" }),
              })}
          </p>
          {!!sync?.skipped.length && (
            <p className="mt-2 text-[13px] text-fg-tertiary">
              {t("spotify.skipped", { names: sync.skipped.join(", ") })}
            </p>
          )}
        </>
      )}
      {sync?.error && !sync.running && (
        <p role="alert" className="mt-2 text-[13px] text-status-error">
          {t(sync.error === "invalid_input" ? "spotify.size" : (REASONS[sync.error] ?? `error.${sync.error}`))}
        </p>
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
                void change("other", () => api.spotifyUseCookie(cookie));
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
