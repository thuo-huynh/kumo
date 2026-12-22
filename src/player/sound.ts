/** Tells the native engine how Settings want it to sound. */
import { useEffect } from "react";
import { api, type EngineSound, type Settings } from "../lib/api";
import { gains } from "../lib/equalizer";
import { useSettings } from "../stores/settings";

export const soundOf = (settings: Settings): EngineSound => ({
  eq: gains(settings.eqEnabled ? settings.eqGains : []),
  normalize: settings.normalize,
});

export function connectSound(send = api.engineSound, settings = useSettings) {
  let last = "";
  const update = () => {
    const now = settings.getState();
    // The engine starts with the first thing it is told: not while WebView2 plays.
    if (now.audioEngine !== "native") return void (last = "");
    const sound = soundOf(now);
    const key = JSON.stringify(sound);
    if (key === last) return;
    last = key;
    send(sound)?.catch(() => {});
  };
  const off = settings.subscribe(update);
  update();
  return off;
}

export function useSoundSettings() {
  useEffect(() => connectSound(), []);
}
