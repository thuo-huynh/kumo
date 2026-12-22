/** Casting: the button on the player bar, the device list, and where the sound is. */
import { Dialog } from "radix-ui";
import { useCallback, useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import CastIcon from "../assets/icons/cast.svg?react";
import { toApiError } from "../lib/api";
import { cast, useCast, type CastDevice } from "../player/cast";
import { usePlayer } from "../player/store";
import { useSettings } from "../stores/settings";
import { toast } from "../stores/ui";
import { speedOf } from "../lib/speed";
import { useJam } from "../player/jamState";
import { dialogContent, dialogOverlay, IconButton, secondaryButton } from "./ui";

function Devices({ close }: { close: () => void }) {
  const { t } = useTranslation();
  const [devices, setDevices] = useState<CastDevice[] | null>(null);
  const connecting = useCast((s) => s.connecting);
  const name = useCast((s) => s.name);

  const search = useCallback(() => {
    setDevices(null);
    cast.discover().then(setDevices, (error) => {
      const { code, message } = toApiError(error);
      toast(`${t(`error.${code}`)} ${message}`, "error");
      setDevices([]);
    });
  }, [t]);
  useEffect(search, [search]);

  return (
    <>
      <p className="mt-1 text-[13px] text-fg-tertiary">{t("cast.about")}</p>
      <div className="mt-3 max-h-72 overflow-y-auto" aria-live="polite">
        {devices === null && <p className="text-[13px] text-fg-tertiary">{t("cast.searching")}</p>}
        {devices?.length === 0 && <p className="text-[13px] text-fg-tertiary">{t("cast.none")}</p>}
        {devices?.map((device) => (
          <button
            key={device.id}
            type="button"
            className="flex h-10 w-full items-center justify-between gap-3 rounded-control px-3 text-left hover:bg-overlay-hover disabled:opacity-40"
            disabled={connecting !== null}
            onClick={() => void cast.start(device).then(() => useCast.getState().name !== null && close())}
          >
            <span className="min-w-0 truncate">{device.name}</span>
            <span className="shrink-0 text-[13px] text-fg-tertiary">
              {connecting === device.id ? t("cast.connecting") : t(`cast.kind.${device.kind}`)}
            </span>
          </button>
        ))}
      </div>
      <div className="mt-3 flex justify-end gap-2">
        <button type="button" className={secondaryButton} disabled={devices === null} onClick={search}>
          {t("cast.refresh")}
        </button>
        {name !== null && (
          <button type="button" className={secondaryButton} onClick={cast.stop}>
            {t("cast.stop")}
          </button>
        )}
      </div>
    </>
  );
}

export function CastButton() {
  const { t } = useTranslation();
  const [open, setOpen] = useState(false);
  const casting = useCast((s) => s.name !== null);
  return (
    <>
      <IconButton label={t("cast.title")} active={casting} onClick={() => setOpen(true)}>
        <CastIcon className="size-4" />
      </IconButton>
      <Dialog.Root open={open} onOpenChange={setOpen}>
        <Dialog.Portal>
          <Dialog.Overlay className={dialogOverlay} />
          <Dialog.Content className={dialogContent} aria-describedby={undefined}>
            <Dialog.Title className="font-display text-[18px] font-bold">{t("cast.title")}</Dialog.Title>
            <Devices close={() => setOpen(false)} />
          </Dialog.Content>
        </Dialog.Portal>
      </Dialog.Root>
    </>
  );
}

/** Above the player bar while casting, and after the device was lost. */
export function CastBanner() {
  const { t } = useTranslation();
  const name = useCast((s) => s.name);
  const lost = useCast((s) => s.lost);
  const own = useSettings((s) => s.playbackSpeed);
  const hosts = useJam((s) => s.speed);
  const unapplied = (hosts ?? speedOf(own)) !== 1;
  if (name === null && lost === null) return null;
  return (
    <div
      role="status"
      className="flex items-center justify-end gap-3 border-t border-hairline-subtle bg-bg-raised px-5 py-1"
    >
      {name !== null ? (
        <>
          {unapplied && <span className="text-[13px] text-fg-tertiary">{t("cast.noSpeed")}</span>}
          <span className="text-[13px] text-accent">{t("cast.playingOn", { name })}</span>
          <button type="button" className={secondaryButton} onClick={cast.stop}>
            {t("cast.stop")}
          </button>
        </>
      ) : (
        <>
          <span className="text-[13px] text-status-error">{t("cast.lost", { name: lost })}</span>
          <button
            type="button"
            className={secondaryButton}
            onClick={() => {
              useCast.setState({ lost: null });
              if (usePlayer.getState().status === "paused") usePlayer.getState().toggle();
            }}
          >
            {t("cast.playHere")}
          </button>
          <button type="button" className={secondaryButton} onClick={() => useCast.setState({ lost: null })}>
            {t("cast.dismiss")}
          </button>
        </>
      )}
    </div>
  );
}
