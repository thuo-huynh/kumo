/** The accounts listens are sent to: ListenBrainz and Last.fm. */
import { useQuery, useQueryClient } from "@tanstack/react-query";
import { useState, type ReactNode } from "react";
import { useTranslation } from "react-i18next";
import { api, toApiError, type ScrobbleService, type ScrobbleStatus } from "../lib/api";
import { showsApi } from "../lib/shows";
import { toast } from "../stores/ui";
import { input, Row, smallButton } from "./ui";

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
      className={`min-w-52 flex-1 ${input}`}
      value={value}
      onChange={(e) => onChange(e.target.value)}
    />
  );
}

/** What an account's row says and offers once someone is signed in. */
function Account({
  service,
  name,
  about,
  account: { status, busy, run },
  children,
}: {
  service: ScrobbleService;
  name: string;
  about: string;
  account: AccountState;
  children: ReactNode;
}) {
  const { t } = useTranslation();
  const on = !!status && status.userName !== null;
  return (
    <section aria-label={name} className="border-b border-hairline-subtle [&>div]:border-0">
      <Row
        title={name}
        hint={
          on ? (
            <>
              {t("scrobble.connected", { name: status.userName })}
              {status.waiting > 0 && <> {t("scrobble.waiting", { count: status.waiting })}</>}
            </>
          ) : status && !status.supported ? (
            t("scrobble.needsWindows")
          ) : (
            about
          )
        }
      >
        {on && (
          <button type="button" className={smallButton} disabled={busy} onClick={() => void run(() => api.scrobbleSignOut(service))}>
            {t("scrobble.disconnect")}
          </button>
        )}
      </Row>
      {on && status.refused && (
        <p role="alert" className="pb-4 text-status-error">
          {t(service === "lastfm" ? "scrobble.lastfmRefused" : "scrobble.refused")}
        </p>
      )}
      {status?.supported && !on && <div className="pb-4">{children}</div>}
    </section>
  );
}

export function Scrobbling() {
  const { t } = useTranslation();
  const account = useAccount("listenbrainz");
  const { busy, run } = account;
  const [token, setToken] = useState("");
  return (
    <Account service="listenbrainz" name="ListenBrainz" about={t("scrobble.about")} account={account}>
      <form
        className="flex flex-wrap gap-2"
        onSubmit={(e) => {
          e.preventDefault();
          void run(() => api.scrobbleSignIn(token)).then((done) => done && setToken(""));
        }}
      >
        <Secret label={t("scrobble.token")} value={token} onChange={setToken} />
        <button type="submit" className={`${smallButton} !h-10`} disabled={busy || !token.trim()}>
          {t("scrobble.connect")}
        </button>
      </form>
    </Account>
  );
}

const KEY_PAGE = "https://www.last.fm/api/account/create";

export function LastFm() {
  const { t } = useTranslation();
  const account = useAccount("lastfm");
  const { busy, run } = account;
  const [key, setKey] = useState("");
  const [secret, setSecret] = useState("");
  /** The page of Last.fm is open, and waits for a yes. */
  const [asked, setAsked] = useState(false);
  const finish = async () => {
    const done = await run(api.lastfmFinish, (code) => (code === "not_found" ? t("scrobble.notYet") : undefined));
    if (!done) return;
    setAsked(false);
    setKey("");
    setSecret("");
  };
  return (
    <Account service="lastfm" name="Last.fm" about={t("scrobble.lastfmAbout")} account={account}>
      {asked ? (
        <>
          <p>{t("scrobble.sayYes")}</p>
          <div className="mt-3 flex gap-2">
            <button type="button" className={smallButton} disabled={busy} onClick={() => void finish()}>
              {t("scrobble.saidYes")}
            </button>
            <button type="button" className={smallButton} disabled={busy} onClick={() => setAsked(false)}>
              {t("scrobble.again")}
            </button>
          </div>
        </>
      ) : (
        <form
          className="flex flex-wrap items-center gap-2"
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
          <button type="submit" className={`${smallButton} !h-10`} disabled={busy || !key.trim() || !secret.trim()}>
            {t("scrobble.connect")}
          </button>
          <button type="button" className="text-[14px] font-semibold text-accent hover:underline" onClick={() => void showsApi.openLink(KEY_PAGE)}>
            {t("scrobble.makeKey")}
          </button>
        </form>
      )}
    </Account>
  );
}
