/** The Phone remote: its switch, pairing and paired devices, and where the sound is. */
import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { api, type RemoteStatus } from "../lib/api";
import { useFail } from "../lib/useFail";
import { useRemoteOutput } from "../player/remote";
import { Banner, Row, smallButton, SwitchRow } from "./ui";

export function RemoteSettings() {
  const { t, i18n } = useTranslation();
  const [status, setStatus] = useState<RemoteStatus | null>(null);
  const [pairing, setPairing] = useState<{ url: string; qr: string } | null>(null);
  // A phone connecting or leaving changes the list.
  const clients = useRemoteOutput((s) => s.clients);
  const fail = useFail(true);

  useEffect(() => {
    api.remoteStatus().then(setStatus, () => {});
  }, [clients]);

  const enabled = status?.enabled ?? false;
  return (
    <>
      <SwitchRow
        label={t("remote.enable")}
        hint={t("remote.warning")}
        checked={enabled}
        disabled={!status}
        onChange={(on) => {
          setPairing(null);
          api.setRemoteEnabled(on).then(setStatus, fail);
        }}
      />
      {enabled && status && (
        <>
          <Row title={t("remote.devices")} hint={status.devices.length === 0 && !pairing ? t("remote.none") : undefined}>
            {!pairing && (
              <button type="button" className={smallButton} onClick={() => api.pairRemote().then(setPairing, fail)}>
                {t("remote.pair")}
              </button>
            )}
          </Row>
          {pairing && (
            <div className="flex flex-wrap items-center gap-6 border-b border-hairline-subtle py-5">
              <img
                alt={t("remote.qr")}
                src={`data:image/svg+xml,${encodeURIComponent(pairing.qr)}`}
                width={200}
                height={200}
                className="rounded-surface bg-white p-2"
              />
              <div className="min-w-52 flex-1">
                <p className="text-fg-secondary">{t("remote.scan")}</p>
                <p className="mt-2 font-mono text-[12px] break-all select-text">{pairing.url}</p>
                <button
                  type="button"
                  className={`mt-4 ${smallButton}`}
                  onClick={() => {
                    setPairing(null);
                    api.remoteStatus().then(setStatus, fail);
                  }}
                >
                  {t("remote.done")}
                </button>
              </div>
            </div>
          )}
          {status.devices.map((device) => (
            <Row
              key={device.id}
              title={device.name}
              hint={
                device.connected
                  ? t("remote.connected")
                  : t("remote.lastSeen", { date: new Date(device.lastSeen).toLocaleDateString(i18n.language) })
              }
            >
              <button
                type="button"
                className={smallButton}
                aria-label={t("remote.revokeName", { name: device.name })}
                onClick={() => api.revokeRemote(device.id).then(setStatus, fail)}
              >
                {t("remote.revoke")}
              </button>
            </Row>
          ))}
        </>
      )}
    </>
  );
}

/** Above the player bar while the sound is on a phone. */
export function RemoteBanner() {
  const { t } = useTranslation();
  const name = useRemoteOutput((s) => s.name);
  if (name === null) return null;
  return (
    <Banner text={t("remote.playingOn", { name })}>
      <button type="button" className={smallButton} onClick={() => void api.releaseRemote().catch(() => {})}>
        {t("remote.playHere")}
      </button>
    </Banner>
  );
}
