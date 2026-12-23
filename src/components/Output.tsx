/** Where the native engine plays: the output device and WASAPI exclusive mode. */
import { listen } from "@tauri-apps/api/event";
import { useCallback, useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { api, type OutputDevice } from "../lib/api";
import { useSave } from "../pages/settings/common";
import { useSettings } from "../stores/settings";
import { Row, select, SwitchRow } from "./ui";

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
  const save = useSave();
  const hint = native ? undefined : t("sound.nativeOnly");
  return (
    <>
      <Row title={t("sound.device")} hint={hint} disabled={!native}>
        <select
          aria-label={t("sound.device")}
          className={`w-64 ${select}`}
          disabled={!native}
          value={chosen}
          onChange={(e) => save({ outputDevice: e.target.value })}
        >
          <option value="">{t("sound.systemDefault")}</option>
          {devices?.map((device) => (
            <option key={device.id} value={device.id}>
              {device.name}
            </option>
          ))}
          {chosen && !devices?.some((d) => d.id === chosen) && <option value={chosen}>{t("sound.missing")}</option>}
        </select>
      </Row>
      <SwitchRow
        label={t("sound.exclusive")}
        disabled={!native}
        checked={exclusive}
        onChange={(wasapiExclusive) => save({ wasapiExclusive })}
      />
    </>
  );
}
