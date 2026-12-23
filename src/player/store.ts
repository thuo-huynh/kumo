import { create } from "zustand";
import { api, toApiError, type ApiError, type StreamInfo, type Track, type Transition } from "../lib/api";
import { isSkipped } from "../lib/blocks";
import { needsNetwork, watchNetwork } from "../lib/downloads";
import i18n from "../lib/i18n";
import * as q from "../lib/queue";
import { toast } from "../stores/ui";
import { useSettings } from "../stores/settings";
import { speedOf } from "../lib/speed";
import { dataApi } from "../lib/data";
import { HtmlAudioEngine, type AudioEngine } from "./engine";
import { NativeAudioEngine } from "./native";
import { SwitchableEngine } from "./switch";
import { createListenTracker, type Play } from "./listen";
import { MAX_QUEUES, newSlot, singleQueue, snapshot, type Queues, type QueueSlot } from "./slots";

export { singleQueue };
import { OutputEngine } from "./outputs";
import { isMusic, isSpotify, isYoutube } from "../lib/origin";
import { isSpoken, resumeAt } from "../lib/shows";
import { playedFor, useVideo } from "../lib/video";
import { isStation } from "../lib/stations";
import { createBookmark } from "./spoken";
import { radioApi } from "../lib/radio";
import { useJam } from "./jamState";
import { useSpeed } from "./speed";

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
  /** Takes back a `removeAt`, in the Queue it was in. */
  putBack(queueId: string, track: Track, position: number, item: number): void;
  /** A new order for what comes after the current Track. */
  reorderUpcoming(tracks: Track[]): void;
  move(from: number, to: number): void;
  jumpTo(position: number): void;
  /** Adds marked suggestions among the upcoming Tracks. */
  enhance(suggestions: Track[]): void;
  removeSuggestions(): void;
  retry(): void;
  /** Plays the current Track from another source, at `at`; stopped if it was. */
  reload(at: number): void;
  /** Adds an empty Queue and switches to it; nothing past ten. */
  newQueue(): void;
  switchQueue(id: string): void;
  renameQueue(id: string, name: string): void;
  /** The last Queue stays. */
  deleteQueue(id: string): void;
  /** Tracks whose copy in the Catalog was found, by the id they had. */
  replaceTracks(now: Record<string, Track>): void;
  /** Takes over the Queues saved earlier, stopped where they were. */
  restoreQueues(saved: QueueSlot[], active: string): void;
}

type Resolve = (videoId: string, fresh?: boolean) => Promise<StreamInfo>;

const REPEAT: q.RepeatMode[] = ["off", "all", "one"];

/** One Track straight into the next. */
const STRAIGHT: Transition = { crossfade: 0, autoMix: false };

export function createPlayer(
  engine: AudioEngine,
  resolve: Resolve,
  report: (videoId: string, message: string) => void = () => {},
  skip: (track: Track) => boolean = () => false,
  record: (play: Play) => void = () => {},
  /** How the listener wants one Track to follow another. */
  mixing: () => Transition = () => STRAIGHT,
  /** Tracks like `seed` for Autoplay; absent or empty, the Queue just ends. */
  similar?: (seed: Track, exclude: string[]) => Promise<Track[]>,
  /** Where a Track goes on, and who is told how far it got: podcasts and audiobooks. */
  bookmark?: {
    startOf(track: Track): number;
    tick(track: Track, position: number): void;
    finished(track: Track): void;
    flush(): void;
  },
) {
  /** Kept apart so a new second does not re-render the Queue or Library (ADR-0004). */
  const useProgress = create(() => ({ positionSec: 0, durationSec: 0 }));

  let onQueue = () => {};
  const usePlayer = create<PlayerState>()((set, get) => {
    let generation = 0;
    let wantPlay = false;
    /** The stream for the current Track is in the engine. */
    let loaded = false;
    /** Past halfway: what comes next is kept ready. */
    let armed = false;
    /** What was made ready, and its source once the engine has it. */
    let ready: { key: string; stream?: StreamInfo } | null = null;
    /** The current Track waits, not loaded, until Play is pressed. */
    let parked = false;
    /** Where the Track being loaded is to start. */
    let startAt = 0;
    /** Songs of Spotify's in a row that the Catalog does not have. */
    let lost = 0;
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

    /** `onward` when the Queue got here by itself, and may pass over what cannot play. */
    const load = async (fresh = false, { at = 0, onward = false } = {}) => {
      const track = q.currentTrack(get().queue);
      const mine = ++generation;
      loaded = false;
      armed = false;
      ready = null;
      parked = false;
      // From the beginning means from where it was left, for what is remembered.
      if (track && !at && !fresh) at = bookmark?.startOf(track) ?? 0;
      // A Station is always heard as it is now.
      if (onStation()) at = 0;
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
        lost = 0;
        engine.load(stream.url);
        set({ stream });
        if (startAt > 0) engine.seek(startAt);
        loaded = true;
        if (wantPlay) start();
        else set({ status: "paused" });
      } catch (error) {
        if (mine !== generation) return;
        const { queue } = get();
        // The network went just now: on to what can play without it.
        const gone = isSpotify(track.videoId) && toApiError(error).code === "not_found";
        if (gone) toast(i18n.t("spotify.notFound", { title: track.title }), "error");
        // Once around at most, should nothing in the Queue be found.
        lost = gone ? lost + 1 : 0;
        const on = gone ? lost < queue.order.length : onward && skip(track);
        const next = on && !q.isAtEnd(queue) ? passing(queue, q.advance) : queue;
        if (next === queue) {
          lost = 0;
          return fail(error);
        }
        set({ queue: next });
        void load(false, { onward: onward || gone });
      }
    };

    const onStation = () => isStation(q.currentTrack(get().queue)?.videoId);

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

    /** The Queue as it will be when the current Track ends; null if it stops there. */
    const following = (queue: q.QueueState) => {
      if (queue.repeat === "one") return queue;
      if (q.isAtEnd(queue)) return null;
      const next = passing(queue, q.advance);
      return next === queue ? null : next;
    };

    /** Nothing is mixed where one Track is meant to run into the next. */
    const fadeInto = (queue: q.QueueState, next: q.QueueState) =>
      queue.repeat === "one" ||
      q.runsOn(queue, next) ||
      [queue, next].some((side) => !isMusic(q.currentTrack(side)?.videoId ?? ""))
        ? STRAIGHT
        : mixing();

    /**
     * Keeps the resolver and the engine ready for what the current Track leads to. An
     * engine that cannot carry on by itself only gets the resolver's cache warmed.
     */
    const prepare = () => {
      if (!armed || !loaded) return;
      const next = following(get().queue);
      const id = next ? q.currentTrack(next)!.videoId : "";
      const transition = next ? fadeInto(get().queue, next) : STRAIGHT;
      const key = `${id} ${transition.crossfade} ${transition.autoMix}`;
      if (ready?.key === key) return;
      // Taken back at once, so the engine never carries on into the wrong one.
      if (ready?.stream) engine.prepare?.(null);
      const wanted: typeof ready = (ready = { key });
      const mine = generation;
      if (!id) return;
      resolve(id).then(
        (stream) => {
          if (ready !== wanted || mine !== generation) return;
          // One that goes on midway is loaded and sought when its turn comes.
          if (bookmark?.startOf(q.currentTrack(next!)!)) return;
          wanted.stream = stream;
          engine.prepare?.(stream.url, transition);
        },
        () => {},
      );
    };

    /** Nothing left in the Queue can play, so what comes next is Autoplay's to choose. */
    const atTail = () => {
      const { queue } = get();
      return queue.repeat === "off" && queue.order.length > 0 && following(queue) === null;
    };

    let extending: { key: string; added: Promise<boolean> } | null = null;

    /** Appends similar Tracks to the Queue; false when there is nothing to carry on with. */
    const extend = (): Promise<boolean> => {
      const { queue, activeQueue } = get();
      const seed = q.currentTrack(queue);
      if (!similar || !seed) return Promise.resolve(false);
      const key = `${activeQueue} ${seed.videoId} ${queue.order.length}`;
      if (extending?.key === key) return extending.added;
      const added = similar(
        seed,
        queue.items.map((t) => t.videoId),
      )
        .then((tracks) => {
          const now = get();
          // The user may have moved on while the source was answering.
          const still = now.activeQueue === activeQueue && q.currentTrack(now.queue) === seed && atTail();
          const wanted = still ? (tracks ?? []).filter((t) => !skip(t)) : [];
          if (wanted.length) set({ queue: wanted.reduce(q.addToQueue, now.queue) });
          return wanted.length > 0;
        })
        // A failure leaves the Queue as it is.
        .catch(() => false)
        .then((done) => {
          if (!done && extending?.key === key) extending = null;
          return done;
        });
      extending = { key, added };
      return added;
    };

    /** Nothing in the Queue follows: stop, unless Autoplay has something. */
    const finish = () => {
      const stop = () => {
        wantPlay = false;
        set({ status: "paused" });
      };
      if (!similar || !atTail()) return stop();
      const mine = generation;
      set({ status: "loading" });
      void extend().then((added) => {
        if (mine !== generation || !wantPlay) return;
        const next = added ? passing(get().queue, q.advance) : get().queue;
        if (next === get().queue) return stop();
        set({ queue: next });
        void load(false, { onward: true });
      });
    };

    const heardOut = () => {
      const track = q.currentTrack(get().queue);
      if (track) bookmark?.finished(track);
    };

    const syncProgress = () => {
      useProgress.setState({
        positionSec: engine.getPosition(),
        durationSec: engine.getDuration() || (q.currentTrack(get().queue)?.durationSec ?? 0),
      });
    };

    engine.on("timeupdate", () => {
      if (!loaded) return;
      // Where Retry starts again, should this fail.
      if (engine.getPosition() > 0) startAt = engine.getPosition();
      if (!document.hidden) syncProgress();
      const duration = engine.getDuration();
      const playing = q.currentTrack(get().queue);
      if (playing && get().status === "playing") {
        listen.tick(playing, engine.getPosition(), duration);
        bookmark?.tick(playing, engine.getPosition());
      }
      if (!armed && duration > 0 && engine.getPosition() / duration >= 0.5) {
        armed = true;
        // What Autoplay adds is prepared like any Track the Queue already held.
        if (atTail()) void extend();
      }
      // Each time, as what is blocked can change under it.
      prepare();
    });
    engine.on("advanced", (url) => {
      if (!loaded) return;
      listen.end(true);
      heardOut();
      const next = following(get().queue);
      const expected = ready?.stream;
      armed = false;
      ready = null;
      if (!next) {
        engine.pause();
        return finish();
      }
      set({ queue: next });
      // The Queue changed as the engine was carrying on into the old choice.
      if (!expected || url !== expected.url) return void load();
      set({ stream: expected });
      generation++;
      startAt = 0;
      syncProgress();
    });
    engine.on("durationchange", () => loaded && syncProgress());
    engine.on("loadedmetadata", () => loaded && syncProgress());
    engine.on("playing", () => {
      if (!loaded) return;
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
      if (onStation()) return fail({ code: "stream", message: "The station stopped sending" });
      listen.end(true);
      heardOut();
      const { queue } = get();
      if (queue.repeat === "one") {
        engine.seek(0);
        start();
      } else {
        const next = q.isAtEnd(queue) ? queue : passing(queue, q.advance);
        if (next === queue) return finish();
        set({ queue: next });
        void load(false, { onward: true });
      }
    });
    onQueue = prepare;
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
      renameQueue(id, name) {
        set({ queues: get().queues.map((s) => (s.id === id ? { ...s, name: name.trim() || undefined } : s)) });
      },
      move(from, to) {
        set({ queue: q.move(get().queue, from, to) });
        armed = false;
      },
      deleteQueue(id) {
        const { queues, activeQueue } = get();
        const at = queues.findIndex((s) => s.id === id);
        if (at < 0 || queues.length === 1) return;
        const rest = current().filter((s) => s.id !== id);
        set({ queues: rest });
        if (id === activeQueue) activate(rest[Math.min(at, rest.length - 1)]);
      },
      replaceTracks(now) {
        const queue = q.replaceTracks(get().queue, now);
        const queues = get().queues.map((slot) => ({ ...slot, queue: q.replaceTracks(slot.queue, now) }));
        if (queue !== get().queue || queues.some((slot, i) => slot.queue !== get().queues[i].queue))
          set({ queue, queues });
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
          // Stopped and not paused: it goes on without us.
          if (onStation()) return park(0);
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
        if (onStation()) return;
        if (parked) return useProgress.setState({ positionSec: sec });
        if (!loaded) return;
        engine.seek(sec);
        startAt = sec;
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
      },
      cycleRepeat() {
        const { queue } = get();
        set({ queue: q.setRepeat(queue, REPEAT[(REPEAT.indexOf(queue.repeat) + 1) % REPEAT.length]) });
      },
      playNext(track) {
        const { queue } = get();
        if (queue.order.length === 0) return get().playQueue([track]);
        set({ queue: q.playNext(queue, track) });
      },
      addToQueue(track) {
        const { queue } = get();
        if (queue.order.length === 0) return get().playQueue([track]);
        set({ queue: q.addToQueue(queue, track) });
      },
      reorderUpcoming(tracks) {
        set({ queue: q.reorderUpcoming(get().queue, tracks) });
      },
      removeAt(position) {
        const { queue } = get();
        const current = position === queue.position;
        const wasLast = position === queue.order.length - 1;
        const playing = wantPlay;
        set({ queue: q.removeAt(queue, position) });
        if (!current) return;
        // Removing the current Track moves on; past the end it stays stopped.
        void load();
        if (!playing || wasLast) wantPlay = false;
      },
      putBack(queueId, track, position, item) {
        const { queue, queues, activeQueue } = get();
        if (queueId === activeQueue) return set({ queue: q.putBack(queue, track, position, item) });
        const back = (slot: QueueSlot) => (slot.id === queueId ? { ...slot, queue: q.putBack(slot.queue, track, position, item) } : slot);
        set({ queues: queues.map(back) });
      },
      jumpTo(position) {
        const { queue } = get();
        if (position < 0 || position >= queue.order.length) return;
        set({ queue: { ...queue, position } });
        void load();
      },
      enhance(suggestions) {
        set({ queue: q.enhance(get().queue, suggestions) });
        armed = false;
      },
      removeSuggestions() {
        set({ queue: q.removeSuggestions(get().queue) });
        // It may now be the end of the Queue, which Autoplay looks at when half way.
        armed = false;
      },
      retry() {
        void load(true, { at: startAt });
      },
      reload(at) {
        const { status } = get();
        if (status === "paused" || status === "idle") park(at);
        else void load(false, { at });
      },
    };
  });

  usePlayer.subscribe((state, before) => {
    if (state.queue !== before.queue) onQueue();
    if (state.status !== "playing" && before.status === "playing") bookmark?.flush();
  });

  return { usePlayer, useProgress };
}

const engine = new SwitchableEngine({
  webview: () => new HtmlAudioEngine(),
  native: () => new NativeAudioEngine(),
});
/** Where the sound comes out: this computer, or a paired phone. */
export const output = new OutputEngine(engine);

/** A Jam guest plays at the host's speed, not its own. */
const applySpeed = () => {
  const { playbackSpeed, spokenSpeed } = useSettings.getState();
  const id = q.currentTrack(usePlayer.getState().queue)?.videoId ?? "";
  // What is sent now cannot be heard faster than it comes.
  const own = isStation(id) ? 1 : speedOf(isSpoken(id) ? spokenSpeed : playbackSpeed);
  const speed = useJam.getState().speed ?? own;
  useSpeed.setState({ speed });
  output.setSpeed(speed);
};
useSettings.subscribe((settings) => {
  engine.select(settings.audioEngine);
  applySpeed();
});
useJam.subscribe(applySpeed);

export const { usePlayer, useProgress } = createPlayer(
  output,
  watchNetwork(async (id, fresh) => {
    if (!isSpotify(id)) return api.resolveStream(playedFor(id), fresh);
    const track = await api.spotifyFind(id);
    usePlayer.getState().replaceTracks({ [id]: track });
    return api.resolveStream(playedFor(track.videoId), fresh);
  }),
  api.playbackFailed,
  (track) => isSkipped(track) || needsNetwork(track),
  (play) => void dataApi.recordPlay(play),
  () => {
    const { crossfadeSec, autoMix } = useSettings.getState();
    return { crossfade: crossfadeSec, autoMix };
  },
  async (seed, exclude) => {
    // A Jam guest follows the host's Queue, so adds nothing of its own.
    if (useSettings.getState().autoplayOff || useJam.getState().role === "guest") return [];
    // A radio only knows YouTube ids; after anything else the Queue just ends.
    if (!isYoutube(seed.videoId)) return [];
    return radioApi.radio({ kind: "track", videoId: seed.videoId }, exclude);
  },
  { startOf: resumeAt, ...createBookmark() },
);
usePlayer.subscribe((state, before) => state.queue !== before.queue && applySpeed());

// A music video stands in for its song only while that plays.
usePlayer.subscribe((state) => {
  const { instead } = useVideo.getState();
  if (instead && q.currentTrack(state.queue)?.videoId !== instead.of) useVideo.setState({ instead: null });
});

const ticks = new Set<() => void>();
output.on("timeupdate", () => ticks.forEach((tick) => tick()));
/** Called when the position of the sound was just told, so that it is exact. */
export function onTick(tick: () => void) {
  ticks.add(tick);
  return () => void ticks.delete(tick);
}
