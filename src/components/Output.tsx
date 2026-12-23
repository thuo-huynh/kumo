/** Where the native engine plays: the output device and WASAPI exclusive mode. */
import { listen } from "@tauri-apps/api/event";
import { useCallback, useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { api, toApiError, type OutputDevice, type Settings } from "../lib/api";
import { updateSettings, useSettings } from "../stores/settings";
import { toast } from "../stores/ui";
import { HeadphoneSettings } from "./Headphones";

/** The outputs present now, kept up to date as they are plugged and unplugged. */
export function useOutputDevices(enabled: boolean) {
  const [devices, setDevices] = useState<OutputDevice[] | null>(null);
  const load = useCallback(() => {
    api.outputDevices().then(
      (found) => setDevices(found ?? []),
      () => setDevices([]),
    );
  }, []);
  useEffect(() => {
    if (!enabled) return;
    load();
    const stop = listen("output-devices", load);
    // Where nothing announces changes, coming back to the window looks again.
    window.addEventListener("focus", load);
    return () => {
      window.removeEventListener("focus", load);
      void stop.then((off) => off());
    };
  }, [enabled, load]);
  return devices;
}

export function OutputSettings() {
  const { t } = useTranslation();
  const native = useSettings((s) => s.audioEngine === "native");
  const chosen = useSettings((s) => s.outputDevice);
  const exclusive = useSettings((s) => s.wasapiExclusive);
  const devices = useOutputDevices(native);
  const save = (change: Partial<Settings>) =>
    updateSettings(change).catch((e) => toast(t(`error.${toApiError(e).code}`), "error"));

  if (!native) return <p className="mt-2 max-w-xl text-[13px] text-fg-secondary">{t("sound.nativeOnly")}</p>;
  return (
    <div className="mt-4 flex max-w-xl flex-col items-start gap-3">
      <label className="flex max-w-full items-center gap-2">
        {t("sound.device")}
        <select
          className="h-9 min-w-0 rounded-control border border-hairline-control bg-bg-sunken px-3"
          value={chosen}
          onChange={(e) => void save({ outputDevice: e.target.value })}
        >
          <option value="">{t("sound.systemDefault")}</option>
          {devices?.map((device) => (
            <option key={device.id} value={device.id}>
              {device.name}
            </option>
          ))}
          {chosen && !devices?.some((d) => d.id === chosen) && <option value={chosen}>{t("sound.missing")}</option>}
        </select>
      </label>
      <label className="flex items-center gap-2">
        <input
          type="checkbox"
          className="accent-(--k-accent-base)"
          checked={exclusive}
          onChange={(e) => void save({ wasapiExclusive: e.target.checked })}
        />
        {t("sound.exclusive")}
      </label>
      <HeadphoneSettings devices={devices ?? []} />
    </div>
  );
}
