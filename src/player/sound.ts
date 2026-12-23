/** Tells the native engine how Settings want it to sound. */
import { useEffect } from "react";
import { api, type EngineSound, type Settings } from "../lib/api";
import { gains } from "../lib/equalizer";
import { currentTrack } from "../lib/queue";
import { isSpoken } from "../lib/shows";
import { useSettings } from "../stores/settings";
import { usePlayer } from "./store";

/** `spoken` when it is words that play: only they are trimmed and evened out. */
export const soundOf = (settings: Settings, spoken = false): EngineSound => ({
  eq: gains(settings.eqEnabled ? settings.eqGains : []),
  normalize: settings.normalize,
  loudness: settings.loudness,
  trimSilence: spoken && settings.trimSilence,
  voiceBoost: spoken && settings.voiceBoost,
});

const spokenNow = () => isSpoken(currentTrack(usePlayer.getState().queue)?.videoId ?? "");

export function connectSound(send = api.engineSound, settings = useSettings) {
  let last = "";
  const update = () => {
    const now = settings.getState();
    // The engine starts with the first thing it is told: not while WebView2 plays.
    if (now.audioEngine !== "native") return void (last = "");
    const sound = soundOf(now, spokenNow());
    const key = JSON.stringify(sound);
    if (key === last) return;
    last = key;
    send(sound)?.catch(() => {});
  };
  const off = settings.subscribe(update);
  const offPlayer = usePlayer.subscribe((state, before) => state.queue !== before.queue && update());
  update();
  return () => {
    off();
    offPlayer();
  };
}

export function useSoundSettings() {
  useEffect(() => connectSound(), []);
}
