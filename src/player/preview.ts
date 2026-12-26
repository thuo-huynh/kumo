/** Listening to a piece of a Track without touching the Queue. */
import { create } from "zustand";
import { api, type StreamInfo, type Track } from "../lib/api";
import i18n from "../lib/i18n";
import { isSpotify } from "../lib/origin";
import { isStation } from "../lib/stations";
import { useSettings } from "../stores/settings";
import { toast } from "../stores/ui";
import { HtmlAudioEngine, type AudioEngine } from "./engine";
import { useJam } from "./jamState";
import { output, usePlayer } from "./store";

const PREVIEW_MS = 20_000;
/** Where a song tends to be in full swing. */
const FROM = 0.35;
const FADE_STEPS = 10;
const FADE_STEP_MS = 25;

/** The Track being previewed. */
export const usePreview = create(() => ({ track: null as Track | null }));

interface Playing {
  status: string;
  volume: number;
  muted?: boolean;
  toggle(): void;
}

const startOf = ({ videoId, durationSec }: Track) => {
  const sec = PREVIEW_MS / 1000;
  // A station has no middle, and what is shorter than the preview is heard whole.
  return isStation(videoId) || durationSec <= sec ? 0 : Math.floor(Math.min(durationSec * FROM, durationSec - sec));
};

/**
 * Plays a Track on a second engine, so the Queue and the position of what was
 * playing stay exactly where they were, and nothing is recorded as a listen.
 */
export function createPreview(
  engine: () => AudioEngine,
  resolve: (track: Track) => Promise<StreamInfo>,
  player: () => Playing,
  /** Makes what was playing softer, from 1 to 0; absent or false, it stops at once. */
  hear: (level: number) => boolean = () => false,
  failed: (track: Track) => void = () => {},
) {
  let audio: AudioEngine | undefined;
  let generation = 0;
  /** What was playing was paused for the preview, and waits to go on. */
  let held = false;
  let timer: ReturnType<typeof setTimeout> | undefined;
  let ramp: ReturnType<typeof setInterval> | undefined;

  const fade = (from: number, to: number, done: () => void = () => {}) => {
    clearInterval(ramp);
    if (!hear(from)) return done();
    let step = 0;
    ramp = setInterval(() => {
      step++;
      hear(from + ((to - from) * step) / FADE_STEPS);
      if (step < FADE_STEPS) return;
      clearInterval(ramp);
      done();
    }, FADE_STEP_MS);
  };

  const silence = () => {
    generation++;
    clearTimeout(timer);
    clearInterval(ramp);
    audio?.pause();
    usePreview.setState({ track: null });
  };

  const stop = () => {
    if (!usePreview.getState().track) return;
    silence();
    const waiting = held && player().status === "paused";
    held = false;
    if (!waiting) return void hear(1);
    // Silent before it sounds again.
    hear(0);
    player().toggle();
    fade(0, 1);
  };

  const start = async (track: Track, from = startOf(track)) => {
    // From one preview to the next, what was playing stays paused.
    silence();
    const mine = generation;
    usePreview.setState({ track });
    const quiet = new Promise<void>((resolve) => {
      const { status } = player();
      if (status !== "playing" && status !== "loading") return resolve();
      fade(1, 0, () => {
        const { status, toggle } = player();
        if (status === "playing" || status === "loading") {
          held = true;
          toggle();
        }
        hear(1);
        resolve();
      });
    });
    try {
      const [stream] = await Promise.all([resolve(track), quiet]);
      if (mine !== generation) return;
      audio ??= engine();
      audio.setVolume(player().volume);
      audio.setMuted(player().muted ?? false);
      audio.load(stream.url);
      if (from > 0) audio.seek(from);
      await audio.play();
      if (mine === generation) timer = setTimeout(stop, PREVIEW_MS);
    } catch {
      if (mine !== generation) return;
      stop();
      failed(track);
    }
  };

  /** The Player changed: its volume is the preview's too, and once it plays the preview is over. */
  const follow = () => {
    if (!usePreview.getState().track) return;
    const { status, volume, muted } = player();
    audio?.setVolume(volume);
    audio?.setMuted(muted ?? false);
    if (held && status !== "paused") {
      held = false;
      stop();
    }
  };

  return { start, stop, follow };
}

export const preview = createPreview(
  () => new HtmlAudioEngine(),
  async (track) => api.resolveStream(isSpotify(track.videoId) ? (await api.spotifyFind(track.videoId)).videoId : track.videoId),
  () => usePlayer.getState(),
  (level) => {
    output.setVolume(usePlayer.getState().volume * level);
    // A phone or a speaker takes each step over the network, so it just stops.
    return output.isHere();
  },
  (track) => toast(i18n.t("preview.failed", { title: track.title }), "error"),
);
usePlayer.subscribe(preview.follow);

/** Everyone in a Jam hears the same, so nobody previews there. */
export const canPreview = () => useSettings.getState().songPreview !== "off" && useJam.getState().role === null;
