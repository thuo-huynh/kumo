/** Casting: the button on the player bar, the device list, and where the sound is. */
import { useCallback, useEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import CastIcon from "../assets/icons/cast.svg?react";
import TvIcon from "../assets/icons/tv.svg?react";
import { useFail } from "../lib/useFail";
import { cast, useCast, type CastDevice } from "../player/cast";
import { usePlayer } from "../player/store";
import { useSpeed } from "../player/speed";
import { Banner, IconButton, Modal, smallButton } from "./ui";

function Devices({ close }: { close: () => void }) {
  const { t } = useTranslation();
  const [devices, setDevices] = useState<CastDevice[] | null>(null);
  const connecting = useCast((s) => s.connecting);
  const name = useCast((s) => s.name);

  const fail = useFail(true);
  const failed = useRef(fail);
  failed.current = fail;
  const search = useCallback(() => {
    setDevices(null);
    cast.discover().then(setDevices, (error) => {
      failed.current(error);
      setDevices([]);
    });
  }, []);
  useEffect(search, [search]);

  return (
    <>
      <div className="flex flex-col" aria-live="polite">
        {devices === null && <p className="py-3 text-fg-secondary">{t("cast.searching")}</p>}
        {devices?.length === 0 && <p className="py-3 text-fg-secondary">{t("cast.none")}</p>}
        {devices?.map((device) => (
          <button
            key={device.id}
            type="button"
            className="-mx-3 flex h-[62px] items-center gap-4 rounded-surface px-3 text-left hover:bg-overlay-hover disabled:opacity-40"
            disabled={connecting !== null}
            onClick={() => void cast.start(device).then(() => useCast.getState().name !== null && close())}
          >
            <TvIcon className="size-5 shrink-0 text-fg-secondary" />
            <span className="min-w-0 flex-1 truncate font-semibold">{device.name}</span>
            <span className="shrink-0 text-[14px] text-fg-secondary">
              {connecting === device.id ? t("cast.connecting") : t(`cast.kind.${device.kind}`)}
            </span>
          </button>
        ))}
      </div>
      <div className="mt-6 flex justify-end gap-2.5">
        <button type="button" className={smallButton} disabled={devices === null} onClick={search}>
          {t("cast.refresh")}
        </button>
        {name !== null && (
          <button type="button" className={smallButton} onClick={cast.stop}>
            {t("cast.stop")}
          </button>
        )}
      </div>
    </>
  );
}

export function CastDialog({ open, onClose }: { open: boolean; onClose: () => void }) {
  const { t } = useTranslation();
  return (
    <Modal open={open} onClose={onClose} title={t("cast.title")} about={t("cast.about")}>
      <Devices close={onClose} />
    </Modal>
  );
}

export function CastButton() {
  const { t } = useTranslation();
  const [open, setOpen] = useState(false);
  const casting = useCast((s) => s.name !== null);
  return (
    <>
      <IconButton label={t("cast.title")} active={casting} onClick={() => setOpen(true)}>
        <CastIcon className="size-[18px]" />
      </IconButton>
      <CastDialog open={open} onClose={() => setOpen(false)} />
    </>
  );
}

/** Above the player bar while casting, and after the device was lost. */
export function CastBanner() {
  const { t } = useTranslation();
  const name = useCast((s) => s.name);
  const lost = useCast((s) => s.lost);
  const unapplied = useSpeed((s) => s.speed) !== 1;
  if (name !== null)
    return (
      <Banner text={t("cast.playingOn", { name })}>
        {unapplied && <span className="text-[14px] text-fg-secondary">{t("cast.noSpeed")}</span>}
        <button type="button" className={smallButton} onClick={cast.stop}>
          {t("cast.stop")}
        </button>
      </Banner>
    );
  if (lost === null) return null;
  return (
    <Banner text={t("cast.lost", { name: lost })} tone="text-status-error">
      <button
        type="button"
        className={smallButton}
        onClick={() => {
          useCast.setState({ lost: null });
          if (usePlayer.getState().status === "paused") usePlayer.getState().toggle();
        }}
      >
        {t("cast.playHere")}
      </button>
      <button type="button" className={smallButton} onClick={() => useCast.setState({ lost: null })}>
        {t("cast.dismiss")}
      </button>
    </Banner>
  );
}
