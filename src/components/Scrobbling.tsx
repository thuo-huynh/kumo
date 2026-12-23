/** The accounts listens are sent to: ListenBrainz and Last.fm. */
import { useQuery, useQueryClient } from "@tanstack/react-query";
import { useState } from "react";
import { useTranslation } from "react-i18next";
import { api, toApiError, type ScrobbleService, type ScrobbleStatus } from "../lib/api";
import { showsApi } from "../lib/shows";
import { toast } from "../stores/ui";
import { secondaryButton } from "./ui";

function useAccount(service: ScrobbleService) {
  const { t } = useTranslation();
  const client = useQueryClient();
  const key = ["scrobble", service];
  const { data: status } = useQuery({
    queryKey: key,
    queryFn: () => api.scrobbleStatus(service).catch(() => null),
  });
  const [busy, setBusy] = useState(false);
  /** Says whether it worked. A call that gives a status shows it. */
  const run = async (call: () => Promise<ScrobbleStatus | void>, explain?: (code: string) => string | undefined) => {
    setBusy(true);
    try {
      const next = await call();
      if (next) client.setQueryData(key, next);
      return true;
    } catch (error) {
      const { code, message } = toApiError(error);
      toast(explain?.(code) ?? `${t(`error.${code}`)} ${message}`, "error");
      return false;
    } finally {
      setBusy(false);
    }
  };
  return { status, busy, run };
}

type AccountState = ReturnType<typeof useAccount>;

function Secret({ label, value, onChange }: { label: string; value: string; onChange: (value: string) => void }) {
  return (
    <input
      type="password"
      autoComplete="off"
      aria-label={label}
      placeholder={label}
      className="h-9 w-80 rounded-control border border-hairline-control bg-bg-base px-3 text-[13px]"
      value={value}
      onChange={(e) => onChange(e.target.value)}
    />
  );
}

function Connected({ service, account }: { service: ScrobbleService; account: AccountState }) {
  const { t } = useTranslation();
  const { status, busy, run } = account;
  if (!status || status.userName === null) return null;
  return (
    <>
      <p className="mt-3">{t("scrobble.connected", { name: status.userName })}</p>
      {status.refused && (
        <p role="alert" className="mt-2">
          {t(service === "lastfm" ? "scrobble.lastfmRefused" : "scrobble.refused")}
        </p>
      )}
      {status.waiting > 0 && <p className="mt-2 text-[13px]">{t("scrobble.waiting", { count: status.waiting })}</p>}
      <button
        type="button"
        className={`mt-3 ${secondaryButton}`}
        disabled={busy}
        onClick={() => void run(() => api.scrobbleSignOut(service))}
      >
        {t("scrobble.disconnect")}
      </button>
    </>
  );
}

export function Scrobbling() {
  const { t } = useTranslation();
  const account = useAccount("listenbrainz");
  const { status, busy, run } = account;
  const [token, setToken] = useState("");
  return (
    <section aria-label="ListenBrainz" className="mt-3 max-w-xl">
      <p className="text-[13px] text-fg-secondary">{t("scrobble.about")}</p>
      {status && !status.supported && <p className="mt-3">{t("scrobble.needsWindows")}</p>}
      {status?.supported && status.userName === null && (
        <form
          className="mt-3 flex gap-2"
          onSubmit={(e) => {
            e.preventDefault();
            void run(() => api.scrobbleSignIn(token)).then((done) => done && setToken(""));
          }}
        >
          <Secret label={t("scrobble.token")} value={token} onChange={setToken} />
          <button type="submit" className={secondaryButton} disabled={busy || !token.trim()}>
            {t("scrobble.connect")}
          </button>
        </form>
      )}
      <Connected service="listenbrainz" account={account} />
    </section>
  );
}

const KEY_PAGE = "https://www.last.fm/api/account/create";

export function LastFm() {
  const { t } = useTranslation();
  const account = useAccount("lastfm");
  const { status, busy, run } = account;
  const [key, setKey] = useState("");
  const [secret, setSecret] = useState("");
  /** The page of Last.fm is open, and waits for a yes. */
  const [asked, setAsked] = useState(false);
  return (
    <section aria-label="Last.fm" className="mt-3 max-w-xl">
      <p className="text-[13px] text-fg-secondary">{t("scrobble.lastfmAbout")}</p>
      <button
        type="button"
        className="mt-1 text-[13px] text-accent hover:underline"
        onClick={() => void showsApi.openLink(KEY_PAGE)}
      >
        {t("scrobble.makeKey")}
      </button>
      {status && !status.supported && <p className="mt-3">{t("scrobble.needsWindows")}</p>}
      {status?.supported && status.userName === null && !asked && (
        <form
          className="mt-3 flex flex-col items-start gap-2"
          onSubmit={(e) => {
            e.preventDefault();
            void run(
              () => api.lastfmStart(key, secret),
              (code) => (code === "invalid_input" ? t("scrobble.badKey") : undefined),
            ).then(setAsked);
          }}
        >
          <Secret label="API key" value={key} onChange={setKey} />
          <Secret label="Shared secret" value={secret} onChange={setSecret} />
          <button type="submit" className={secondaryButton} disabled={busy || !key.trim() || !secret.trim()}>
            {t("scrobble.connect")}
          </button>
        </form>
      )}
      {status?.supported && status.userName === null && asked && (
        <div className="mt-3">
          <p>{t("scrobble.sayYes")}</p>
          <div className="mt-2 flex gap-2">
            <button
              type="button"
              className={secondaryButton}
              disabled={busy}
              onClick={() =>
                void run(api.lastfmFinish, (code) => (code === "not_found" ? t("scrobble.notYet") : undefined)).then(
                  (done) => {
                    if (!done) return;
                    setAsked(false);
                    setKey("");
                    setSecret("");
                  },
                )
              }
            >
              {t("scrobble.saidYes")}
            </button>
            <button type="button" className={secondaryButton} disabled={busy} onClick={() => setAsked(false)}>
              {t("scrobble.again")}
            </button>
          </div>
        </div>
      )}
      <Connected service="lastfm" account={account} />
    </section>
  );
}
