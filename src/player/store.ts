import { create } from "zustand";
import { api, toApiError, type ApiError, type StreamInfo, type Track } from "../lib/api";
import { isSkipped } from "../lib/blocks";
import * as q from "../lib/queue";
import { useSettings } from "../stores/settings";
import { dataApi } from "../lib/data";
import { HtmlAudioEngine, type AudioEngine } from "./engine";
import { NativeAudioEngine } from "./native";
import { SwitchableEngine } from "./switch";
import { createListenTracker, type Play } from "./listen";
import { MAX_QUEUES, newSlot, singleQueue, snapshot, type Queues, type QueueSlot } from "./slots";

export { singleQueue };
import { OutputEngine } from "./outputs";

export type PlayerStatus = "idle" | "loading" | "playing" | "paused" | "error";

export interface PlayerState extends Queues {
  queue: q.QueueState;
  status: PlayerStatus;
  volume: number;
  muted: boolean;
  error: ApiError | null;
  /** The source of what the engine holds; `null` until it is known. */
  stream: StreamInfo | null;
  playQueue(tracks: Track[], startIndex?: number, options?: { shuffle?: boolean }): void;
  toggle(): void;
  seek(sec: number): void;
  setVolume(volume: number): void;
  toggleMute(): void;
  next(): void;
  previous(): void;
  toggleShuffle(): void;
  cycleRepeat(): void;
  playNext(track: Track): void;
  addToQueue(track: Track): void;
  removeAt(position: number): void;
  jumpTo(position: number): void;
  retry(): void;
  /** Adds an empty Queue and switches to it; nothing past ten. */
  newQueue(): void;
  switchQueue(id: string): void;
  /** The last Queue stays. */
  deleteQueue(id: string): void;
  /** Takes over the Queues saved earlier, stopped where they were. */
  restoreQueues(saved: QueueSlot[], active: string): void;
}

type Resolve = (videoId: string, fresh?: boolean) => Promise<StreamInfo>;

const REPEAT: q.RepeatMode[] = ["off", "all", "one"];

export function createPlayer(
  engine: AudioEngine,
  resolve: Resolve,
  report: (videoId: string, message: string) => void = () => {},
  skip: (track: Track) => boolean = () => false,
  record: (play: Play) => void = () => {},
) {
  /** Kept apart so a new second does not re-render the Queue or Library (ADR-0004). */
  const useProgress = create(() => ({ positionSec: 0, durationSec: 0 }));

  const usePlayer = create<PlayerState>()((set, get) => {
    let generation = 0;
    let wantPlay = false;
    /** The stream for the current Track is in the engine. */
    let loaded = false;
    let prefetched = false;
    /** The current Track waits, not loaded, until Play is pressed. */
    let parked = false;
    /** Where the Track being loaded is to start. */
    let startAt = 0;
    const listen = createListenTracker(record);

    const fail = (error: unknown) => {
      wantPlay = false;
      const failure = toApiError(error);
      set({ status: "error", error: failure });
      const track = q.currentTrack(get().queue);
      if (track) report(track.videoId, failure.message);
    };

    const start = () => {
      const mine = generation;
      engine.play().catch((error) => {
        // A newer load or a pause interrupts play(); that is not a failure.
        if (mine === generation && wantPlay) fail({ code: "stream", message: `${error} ${engine.getError()}`.trim() });
      });
    };

    const load = async (fresh = false, { at = 0 } = {}) => {
      const track = q.currentTrack(get().queue);
      const mine = ++generation;
      loaded = false;
      prefetched = false;
      parked = false;
      startAt = at;
      engine.pause();
      set({ stream: null });
      // A retry of the same Track carries on the same listen.
      if (!fresh) listen.end(false);
      useProgress.setState({ positionSec: at, durationSec: track?.durationSec ?? 0 });
      if (!track) {
        wantPlay = false;
        set({ status: "idle", error: null });
        return;
      }
      wantPlay = true;
      set({ status: "loading", error: null });
      try {
        const stream = await resolve(track.videoId, fresh);
        if (mine !== generation) return;
        engine.load(stream.url);
        set({ stream });
        if (startAt > 0) engine.seek(startAt);
        loaded = true;
        if (wantPlay) start();
        else set({ status: "paused" });
      } catch (error) {
        if (mine === generation) fail(error);
      }
    };

    /** Shows the current Track stopped at `at`, without fetching anything. */
    const park = (at: number) => {
      const track = q.currentTrack(get().queue);
      if (!track) return void load();
      generation++;
      loaded = false;
      wantPlay = false;
      parked = true;
      engine.pause();
      listen.end(false);
      useProgress.setState({ positionSec: at, durationSec: track.durationSec });
      set({ status: "paused", error: null, stream: null });
    };

    /** Makes `slot` the live Queue; it keeps playing if something was. */
    const activate = (slot: QueueSlot) => {
      const { status } = get();
      const playing = status === "playing" || (status === "loading" && wantPlay);
      set({ activeQueue: slot.id, queue: slot.queue });
      if (playing) void load(false, { at: slot.positionSec });
      else park(slot.positionSec);
    };

    const current = () => snapshot(get(), get().queue, useProgress.getState().positionSec);

    /** `step` repeated past Tracks to skip; unchanged when nothing ahead can play. */
    const passing = (queue: q.QueueState, step: (s: q.QueueState) => q.QueueState) => {
      let next = step(queue);
      for (let i = 0; i < queue.order.length; i++) {
        const track = q.currentTrack(next);
        if (!track || !skip(track)) return next;
        const further = step(next);
        if (further.position === next.position) break;
        next = further;
      }
      return queue;
    };

    const move = (queue: q.QueueState) => {
      if (queue === get().queue) return false;
      const before = get().queue.position;
      set({ queue });
      if (queue.position === before) return false;
      void load();
      return true;
    };

    const nextTrack = () => {
      const { queue } = get();
      const next = passing(queue, q.next);
      return next.position === queue.position ? undefined : q.currentTrack(next);
    };

    const syncProgress = () => {
      useProgress.setState({
        positionSec: engine.getPosition(),
        durationSec: engine.getDuration() || (q.currentTrack(get().queue)?.durationSec ?? 0),
      });
    };

    engine.on("timeupdate", () => {
      if (!loaded) return;
      if (!document.hidden) syncProgress();
      const duration = engine.getDuration();
      const playing = q.currentTrack(get().queue);
      if (playing && get().status === "playing") listen.tick(playing, engine.getPosition(), duration);
      if (!prefetched && duration > 0 && engine.getPosition() / duration >= 0.5) {
        prefetched = true;
        const upcoming = nextTrack();
        // Warms the resolver's cache only; no audio bytes are fetched.
        if (upcoming) resolve(upcoming.videoId).catch(() => {});
      }
    });
    engine.on("durationchange", () => loaded && syncProgress());
    engine.on("loadedmetadata", () => loaded && syncProgress());
    engine.on("playing", () => {
      if (!loaded) return;
      startAt = 0;
      set({ status: "playing", error: null });
    });
    engine.on("waiting", () => loaded && wantPlay && set({ status: "loading" }));
    engine.on(
      "error",
      () =>
        loaded &&
        fail({ code: engine.getErrorCode?.() ?? "stream", message: engine.getError() || "Audio playback failed" }),
    );
    engine.on("ended", () => {
      if (!loaded) return;
      listen.end(true);
      const { queue } = get();
      if (queue.repeat === "one") {
        engine.seek(0);
        start();
      } else {
        const following = q.isAtEnd(queue) ? queue : passing(queue, q.advance);
        if (following === queue) {
          wantPlay = false;
          set({ status: "paused" });
        } else {
          set({ queue: following });
          void load();
        }
      }
    });
    document.addEventListener("visibilitychange", () => {
      if (!document.hidden && loaded) syncProgress();
    });

    return {
      queue: q.emptyQueue(),
      status: "idle",
      volume: 1,
      muted: false,
      error: null,
      stream: null,
      ...singleQueue(),

      newQueue() {
        if (get().queues.length >= MAX_QUEUES) return;
        const slot = newSlot();
        set({ queues: [...current(), slot] });
        activate(slot);
      },
      switchQueue(id) {
        const queues = current();
        const slot = queues.find((s) => s.id === id);
        if (!slot || id === get().activeQueue) return;
        set({ queues });
        activate(slot);
      },
      deleteQueue(id) {
        const { queues, activeQueue } = get();
        const at = queues.findIndex((s) => s.id === id);
        if (at < 0 || queues.length === 1) return;
        const rest = current().filter((s) => s.id !== id);
        set({ queues: rest });
        if (id === activeQueue) activate(rest[Math.min(at, rest.length - 1)]);
      },
      restoreQueues(saved, active) {
        const slot = saved.find((s) => s.id === active);
        if (!slot) return;
        wantPlay = false;
        set({ queues: saved, activeQueue: slot.id, queue: slot.queue });
        park(slot.positionSec);
      },
      playQueue(tracks, startIndex = 0, options) {
        const { shuffle, repeat } = get().queue;
        const wanted = options?.shuffle ?? shuffle;
        let queue = q.playNow(tracks, startIndex, { shuffle: wanted, repeat });
        // The Shuffle button starts anywhere, not always at the first Track.
        if (options?.shuffle && tracks.length > 0) {
          const random = Math.floor(Math.random() * tracks.length);
          queue = q.playNow(tracks, random, { shuffle: true, repeat });
        }
        // Play all and Shuffle are not a choice of the first Track, so it can be passed over.
        const first = q.currentTrack(queue);
        if (options && first && skip(first)) queue = passing(queue, q.next);
        set({ queue });
        void load();
      },
      toggle() {
        const { status } = get();
        if (status === "playing" || (status === "loading" && wantPlay)) {
          wantPlay = false;
          engine.pause();
          set({ status: "paused" });
        } else if (status === "paused") {
          wantPlay = true;
          if (parked) return void load(false, { at: useProgress.getState().positionSec });
          if (!loaded) {
            set({ status: "loading" });
            return;
          }
          set({ status: "playing" });
          start();
        } else if (status === "error") {
          get().retry();
        }
      },
      seek(sec) {
        if (parked) return useProgress.setState({ positionSec: sec });
        if (!loaded) return;
        engine.seek(sec);
        listen.seek(sec);
        useProgress.setState({ positionSec: sec });
      },
      setVolume(volume) {
        const value = Math.min(Math.max(volume, 0), 1);
        engine.setVolume(value);
        engine.setMuted(false);
        set({ volume: value, muted: false });
      },
      toggleMute() {
        engine.setMuted(!get().muted);
        set({ muted: !get().muted });
      },
      next() {
        const { queue } = get();
        const moved = passing(queue, q.next);
        // Repeat all with a single Track wraps onto itself: start it again.
        if (moved !== queue && moved.position === queue.position) void load();
        else move(moved);
      },
      previous() {
        if (!move(q.previous(get().queue))) get().seek(0);
      },
      toggleShuffle() {
        set({ queue: q.toggleShuffle(get().queue) });
        prefetched = false;
      },
      cycleRepeat() {
        const { queue } = get();
        set({ queue: q.setRepeat(queue, REPEAT[(REPEAT.indexOf(queue.repeat) + 1) % REPEAT.length]) });
        prefetched = false;
      },
      playNext(track) {
        const { queue } = get();
        if (queue.order.length === 0) return get().playQueue([track]);
        set({ queue: q.playNext(queue, track) });
        prefetched = false;
      },
      addToQueue(track) {
        const { queue } = get();
        if (queue.order.length === 0) return get().playQueue([track]);
        set({ queue: q.addToQueue(queue, track) });
      },
      removeAt(position) {
        const { queue } = get();
        const current = position === queue.position;
        const wasLast = position === queue.order.length - 1;
        const playing = wantPlay;
        set({ queue: q.removeAt(queue, position) });
        prefetched = false;
        if (!current) return;
        // Removing the current Track moves on; past the end it stays stopped.
        void load();
        if (!playing || wasLast) wantPlay = false;
      },
      jumpTo(position) {
        const { queue } = get();
        if (position < 0 || position >= queue.order.length) return;
        set({ queue: { ...queue, position } });
        void load();
      },
      retry() {
        void load(true, { at: startAt });
      },
    };
  });

  return { usePlayer, useProgress };
}

const engine = new SwitchableEngine({
  webview: () => new HtmlAudioEngine(),
  native: () => new NativeAudioEngine(),
});
useSettings.subscribe((settings) => engine.select(settings.audioEngine));

/** Where the sound comes out: this computer, or a paired phone. */
export const output = new OutputEngine(engine);

export const { usePlayer, useProgress } = createPlayer(
  output,
  api.resolveStream,
  api.playbackFailed,
  isSkipped,
  (play) => void dataApi.recordPlay(play),
);
