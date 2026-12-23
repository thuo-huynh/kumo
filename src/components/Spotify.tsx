/** The Spotify account: signing in, and how the sync that runs by itself is doing. */
import { useQuery, useQueryClient } from "@tanstack/react-query";
import { useState } from "react";
import { useTranslation } from "react-i18next";
import { api, toApiError, type SpotifyStatus } from "../lib/api";
import { toast } from "../stores/ui";
import { input, Row, smallButton } from "./ui";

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

  const on = status?.supported && status.signedIn;
  const state = on
    ? sync?.running
      ? t("spotify.reading")
      : sync?.syncedAt && !sync.error
        ? t("spotify.synced", { at: new Date(sync.syncedAt).toLocaleTimeString(i18n.language, { timeStyle: "short" }) })
        : ""
    : "";
  return (
    <section aria-label="Spotify" className="border-b border-hairline-subtle [&>div]:border-0">
      <Row
        title="Spotify"
        hint={
          on ? (
            <>
              {t("spotify.signedIn", { name: status.name })} <span role="status">{state}</span>
              {!!sync?.skipped.length && <span className="block">{t("spotify.skipped", { names: sync.skipped.join(", ") })}</span>}
            </>
          ) : status && !status.supported ? (
            t("spotify.needsWindows")
          ) : (
            t("spotify.about")
          )
        }
      >
        <div className="flex flex-wrap gap-2">
          {on && (
            <>
              <button
                type="button"
                className={smallButton}
                disabled={!!busy || sync?.running}
                onClick={() => void change("other", api.spotifySync)}
              >
                {t("spotify.sync")}
              </button>
              <button type="button" className={smallButton} disabled={!!busy} onClick={() => void change("other", api.spotifySignOut)}>
                {t("spotify.signOut")}
              </button>
            </>
          )}
          {status?.supported && !status.signedIn && (
            <button type="button" className={smallButton} disabled={!!busy} onClick={() => void change("window", api.spotifySignIn)}>
              {t("spotify.signIn")}
            </button>
          )}
        </div>
      </Row>
      {sync?.error && !sync.running && (
        <p role="alert" className="pb-3 text-status-error">
          {t(sync.error === "invalid_input" ? "spotify.size" : (REASONS[sync.error] ?? `error.${sync.error}`))}
        </p>
      )}
      {status?.supported && !status.signedIn && (
        <div className="pb-4">
          {busy === "window" && <p className="mb-3 text-fg-secondary">{t("spotify.waiting")}</p>}
          <details>
            <summary className="cursor-pointer text-[13px] font-semibold text-fg-secondary">{t("spotify.orCookie")}</summary>
            <p className="mt-2 text-[13px] text-fg-secondary">{t("spotify.cookieHint")}</p>
            <form
              className="mt-3 flex gap-2"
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
                className={`flex-1 ${input}`}
                value={cookie}
                onChange={(e) => setCookie(e.target.value)}
              />
              <button type="submit" className={`${smallButton} !h-10`} disabled={!!busy || !cookie.trim()}>
                {t("spotify.connect")}
              </button>
            </form>
          </details>
        </div>
      )}
    </section>
  );
}
