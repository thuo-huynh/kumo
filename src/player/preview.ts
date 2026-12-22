import { api, type StreamInfo, type Track } from "../lib/api";
import { HtmlAudioEngine, type AudioEngine } from "./engine";
import { usePlayer } from "./store";

const PREVIEW_MS = 20_000;

/**
 * Plays a Track on a second engine, so the Queue and the position of what was
 * playing stay exactly where they were.
 */
export function createPreview(
  engine: () => AudioEngine,
  resolve: (videoId: string) => Promise<StreamInfo>,
  player: () => { status: string; volume: number; toggle(): void },
) {
  let audio: AudioEngine | undefined;
  let generation = 0;
  let resume = false;
  let timer: ReturnType<typeof setTimeout> | undefined;

  const stop = () => {
    generation++;
    clearTimeout(timer);
    audio?.pause();
    if (resume && player().status === "paused") player().toggle();
    resume = false;
  };

  const start = async (track: Track) => {
    stop();
    const mine = ++generation;
    const { status, volume, toggle } = player();
    resume = status === "playing" || status === "loading";
    if (resume) toggle();
    try {
      const stream = await resolve(track.videoId);
      if (mine !== generation) return;
      audio ??= engine();
      audio.setVolume(volume);
      audio.load(stream.url);
      await audio.play();
      if (mine === generation) timer = setTimeout(stop, PREVIEW_MS);
    } catch {
      if (mine === generation) stop();
    }
  };

  return { start, stop };
}

export const preview = createPreview(
  () => new HtmlAudioEngine(),
  api.resolveStream,
  () => usePlayer.getState(),
);
