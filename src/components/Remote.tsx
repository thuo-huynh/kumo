/** The Phone remote: its switch, pairing and paired devices, and where the sound is. */
import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { api, toApiError, type RemoteStatus } from "../lib/api";
import { useRemoteOutput } from "../player/remote";
import { toast } from "../stores/ui";
import { primaryButton, secondaryButton } from "./ui";

export function RemoteSettings() {
  const { t, i18n } = useTranslation();
  const [status, setStatus] = useState<RemoteStatus | null>(null);
  const [pairing, setPairing] = useState<{ url: string; qr: string } | null>(null);
  // A phone connecting or leaving changes the list.
  const clients = useRemoteOutput((s) => s.clients);
  const fail = (error: unknown) => {
    const { code, message } = toApiError(error);
    toast(`${t(`error.${code}`)} ${message}`, "error");
  };

  useEffect(() => {
    api.remoteStatus().then(setStatus, () => {});
  }, [clients]);

  const enabled = status?.enabled ?? false;
  return (
    <fieldset className="mt-3 max-w-xl">
      <legend className="sr-only">{t("remote.title")}</legend>
      <label className="flex items-center gap-2">
        <input
          type="checkbox"
          className="accent-(--k-accent-base)"
          checked={enabled}
          disabled={!status}
          onChange={(e) => {
            setPairing(null);
            api.setRemoteEnabled(e.target.checked).then(setStatus, fail);
          }}
        />
        {t("remote.enable")}
      </label>
      <p className="mt-1 text-[13px] text-fg-secondary">{t("remote.warning")}</p>
      {enabled && status && (
        <>
          {pairing ? (
            <div className="mt-3">
              <p className="text-[13px] text-fg-secondary">{t("remote.scan")}</p>
              <img
                alt={t("remote.qr")}
                src={`data:image/svg+xml,${encodeURIComponent(pairing.qr)}`}
                width={220}
                height={220}
                className="mt-2 rounded-surface"
              />
              <p className="mt-1 font-mono text-[11px] break-all select-text">{pairing.url}</p>
              <button
                type="button"
                className={`mt-2 ${secondaryButton}`}
                onClick={() => {
                  setPairing(null);
                  api.remoteStatus().then(setStatus, fail);
                }}
              >
                {t("remote.done")}
              </button>
            </div>
          ) : (
            <button
              type="button"
              className={`mt-3 ${primaryButton}`}
              onClick={() => api.pairRemote().then(setPairing, fail)}
            >
              {t("remote.pair")}
            </button>
          )}
          <h3 className="mt-4 mb-1 font-semibold">{t("remote.devices")}</h3>
          {status.devices.length === 0 && <p className="text-[13px] text-fg-secondary">{t("remote.none")}</p>}
          {status.devices.map((device) => (
            <div key={device.id} className="flex h-10 items-center justify-between gap-3">
              <span className="min-w-0 truncate">
                {device.name}
                <span className="ml-2 text-[13px] text-fg-secondary">
                  {device.connected
                    ? t("remote.connected")
                    : t("remote.lastSeen", { date: new Date(device.lastSeen).toLocaleDateString(i18n.language) })}
                </span>
              </span>
              <button
                type="button"
                className={secondaryButton}
                aria-label={t("remote.revokeName", { name: device.name })}
                onClick={() => api.revokeRemote(device.id).then(setStatus, fail)}
              >
                {t("remote.revoke")}
              </button>
            </div>
          ))}
        </>
      )}
    </fieldset>
  );
}

/** Above the player bar while the sound is on a phone. */
export function RemoteBanner() {
  const { t } = useTranslation();
  const name = useRemoteOutput((s) => s.name);
  if (name === null) return null;
  return (
    <div className="flex items-center justify-end gap-3 border-t border-hairline-subtle bg-bg-raised px-5 py-1">
      <span className="text-[13px] text-accent">{t("remote.playingOn", { name })}</span>
      <button type="button" className={secondaryButton} onClick={() => void api.releaseRemote().catch(() => {})}>
        {t("remote.playHere")}
      </button>
    </div>
  );
}
