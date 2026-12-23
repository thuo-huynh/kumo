import { beforeEach, describe, expect, it, vi } from "vitest";
import { ApiError, type Track } from "../lib/api";
import { currentTrack } from "../lib/queue";
import type { AudioEngine, EngineEvent } from "./engine";
import { OutputEngine } from "./outputs";
import { createPlayer } from "./store";

class FakeAudioEngine implements AudioEngine {
  url = "";
  playing = false;
  position = 0;
  duration = 100;
  volume = 1;
  muted = false;
  private handlers = new Map<EngineEvent, (url?: string) => void>();
  load(url: string) {
    this.url = url;
    this.position = 0;
  }
  async play() {
    this.playing = true;
    this.emit("playing");
  }
  pause() {
    this.playing = false;
  }
  seek(sec: number) {
    this.position = sec;
  }
  setVolume(v: number) {
    this.volume = v;
  }
  setMuted(m: boolean) {
    this.muted = m;
  }
  getPosition() {
    return this.position;
  }
  getDuration() {
    return this.duration;
  }
  getError() {
    return "MediaError 4";
  }
  on(event: EngineEvent, handler: (url?: string) => void) {
    this.handlers.set(event, handler);
  }
  emit(event: EngineEvent, url?: string) {
    this.handlers.get(event)?.(url);
  }
}

const tracks: Track[] = ["a", "b", "c"].map((id) => ({ videoId: id, title: id, artists: [], durationSec: 100 }));
const flush = () => new Promise((r) => setTimeout(r, 0));

function setup() {
  const engine = new FakeAudioEngine();
  const resolve = vi.fn(async (id: string, _fresh?: boolean) => ({ url: `u:${id}`, mimeType: "audio/webm" }));
  const report = vi.fn();
  const player = createPlayer(engine, resolve, report);
  const state = () => player.usePlayer.getState();
  const current = () => currentTrack(state().queue)?.videoId;
  return { engine, resolve, report, state, current, progress: player.useProgress };
}

describe("player store", () => {
  let t: ReturnType<typeof setup>;
  beforeEach(async () => {
    t = setup();
    t.state().playQueue(tracks, 0);
    await flush();
  });

  it("plays the chosen track, then pauses, seeks and changes volume", () => {
    expect(t.engine.url).toBe("u:a");
    expect(t.state().status).toBe("playing");
    t.state().toggle();
    expect(t.state().status).toBe("paused");
    expect(t.engine.playing).toBe(false);
    t.state().toggle();
    expect(t.state().status).toBe("playing");
    t.state().seek(42);
    expect(t.engine.position).toBe(42);
    expect(t.progress.getState().positionSec).toBe(42);
    t.state().setVolume(0.3);
    t.state().toggleMute();
    expect([t.engine.volume, t.engine.muted]).toEqual([0.3, true]);
  });

  it("advances on ended and stops at the end with repeat off", async () => {
    t.engine.emit("ended");
    await flush();
    expect(t.current()).toBe("b");
    t.state().jumpTo(2);
    await flush();
    t.engine.emit("ended");
    expect(t.current()).toBe("c");
    expect(t.state().status).toBe("paused");
  });

  it("repeat all wraps and repeat one restarts", async () => {
    t.state().cycleRepeat();
    t.state().jumpTo(2);
    await flush();
    t.engine.emit("ended");
    await flush();
    expect(t.current()).toBe("a");
    t.state().cycleRepeat();
    t.engine.position = 99;
    t.engine.emit("ended");
    expect(t.current()).toBe("a");
    expect(t.engine.position).toBe(0);
  });

  it("shuffle keeps the original order to return to", () => {
    t.state().toggleShuffle();
    expect(t.current()).toBe("a");
    t.state().toggleShuffle();
    expect(t.state().queue.order).toEqual([0, 1, 2]);
  });

  it("prefetches the next URL exactly once past halfway", () => {
    t.engine.position = 49;
    t.engine.emit("timeupdate");
    expect(t.resolve).toHaveBeenCalledTimes(1);
    t.engine.position = 50;
    t.engine.emit("timeupdate");
    t.engine.position = 60;
    t.engine.emit("timeupdate");
    expect(t.resolve).toHaveBeenCalledTimes(2);
    expect(t.resolve).toHaveBeenLastCalledWith("b");
  });

  it("turns resolve and audio failures into an error that retry clears", async () => {
    t.resolve.mockRejectedValueOnce(new ApiError("stream", "nope"));
    t.state().next();
    await flush();
    expect(t.state().status).toBe("error");
    expect(t.state().error?.code).toBe("stream");
    t.state().retry();
    await flush();
    expect(t.resolve).toHaveBeenLastCalledWith("b", true);
    expect(t.state().status).toBe("playing");
    t.engine.emit("error");
    expect(t.state().status).toBe("error");
  });

  it("reports a failed Track with the reason from the engine", () => {
    t.engine.emit("error");
    expect(t.report).toHaveBeenCalledWith("a", "MediaError 4");
  });

  it("does not update progress while the window is hidden, and catches up when shown", () => {
    const hidden = vi.spyOn(document, "hidden", "get").mockReturnValue(true);
    t.engine.position = 30;
    t.engine.emit("timeupdate");
    document.dispatchEvent(new Event("visibilitychange"));
    expect(t.progress.getState().positionSec).toBe(0);
    hidden.mockReturnValue(false);
    document.dispatchEvent(new Event("visibilitychange"));
    expect(t.progress.getState().positionSec).toBe(30);
    hidden.mockRestore();
  });

  it("removing the current track plays the following one", async () => {
    t.state().removeAt(0);
    await flush();
    expect(t.current()).toBe("b");
    expect(t.state().status).toBe("playing");
    t.state().removeAt(1);
    t.state().removeAt(0);
    await flush();
    expect(t.state().status).toBe("idle");
  });

  it("removing the current last track does not start playing", async () => {
    t.state().jumpTo(2);
    await flush();
    t.state().removeAt(2);
    await flush();
    expect(t.current()).toBe("b");
    expect(t.engine.playing).toBe(false);
    expect(t.state().status).toBe("paused");
  });

  it("pausing while loading does not start playback when the URL arrives", async () => {
    t.state().next();
    t.state().toggle();
    await flush();
    expect(t.state().status).toBe("paused");
    expect(t.engine.playing).toBe(false);
  });

  it("reports a rejected play() as a stream error", async () => {
    t.engine.play = () => Promise.reject(new Error("NotSupportedError"));
    t.state().next();
    await flush();
    await flush();
    expect(t.state().error?.code).toBe("stream");
  });

  it("play next and add to queue place tracks", () => {
    const extra = (id: string): Track => ({ ...tracks[0], videoId: id });
    t.state().playNext(extra("x"));
    t.state().addToQueue(extra("y"));
    const { order, items } = t.state().queue;
    expect(order.map((i) => items[i].videoId)).toEqual(["a", "x", "b", "c", "y"]);
  });
});

describe("skipped Tracks", () => {
  const make = (skipped: string[]) => {
    const engine = { on: () => {}, pause: () => {}, load: () => {}, play: async () => {}, getError: () => "" };
    return createPlayer(engine as never, async () => ({ url: "u", mimeType: "audio/webm" }), () => {}, (t) =>
      skipped.includes(t.videoId),
    ).usePlayer;
  };
  const tracks = ["a", "b", "c"].map((videoId) => ({ videoId, title: videoId, artists: [], durationSec: 1 }));
  const playing = (player: ReturnType<typeof make>) => {
    const { order, items, position } = player.getState().queue;
    return items[order[position]].videoId;
  };

  it("are passed over by Next and by Play all, but can be picked by hand", () => {
    const player = make(["a", "b"]);
    player.getState().playQueue(tracks, 0, { shuffle: false });
    expect(playing(player)).toBe("c");
    player.getState().playQueue(tracks, 1);
    expect(playing(player)).toBe("b");
  });

  it("leave Next where it is when nothing ahead can play", () => {
    const player = make(["b", "c"]);
    player.getState().playQueue(tracks, 0);
    player.getState().next();
    expect(playing(player)).toBe("a");
  });
});

describe("when the network goes", () => {
  const lost = () => {
    const engine = new FakeAudioEngine();
    let offline = false;
    const resolve = vi.fn(async (id: string) => {
      if (offline && id !== "c") throw new ApiError("network", "offline");
      return { url: `u:${id}`, mimeType: "audio/webm" };
    });
    const { usePlayer } = createPlayer(engine, resolve, undefined, (x) => offline && x.videoId !== "c");
    return { engine, usePlayer, go: () => (offline = true) };
  };

  it("goes on to the next Track that can play, also when it only finds out then", async () => {
    const engine = new FakeAudioEngine();
    let offline = false;
    const resolve = async (id: string) => {
      // The failure itself is how Kumo learns that there is no network.
      if (id === "b") offline = true;
      if (offline && id !== "c") throw new ApiError("network", "offline");
      return { url: `u:${id}`, mimeType: "audio/webm" };
    };
    const { usePlayer } = createPlayer(engine, resolve, undefined, (x) => offline && x.videoId !== "c");
    usePlayer.getState().playQueue(tracks, 0);
    await flush();
    engine.emit("ended");
    await flush();
    await flush();
    expect(engine.url).toBe("u:c");
    expect(usePlayer.getState().status).toBe("playing");
  });

  it("says so when the listener picked a Track that needs it", async () => {
    const t = lost();
    t.go();
    t.usePlayer.getState().playQueue(tracks, 0);
    await flush();
    expect(t.usePlayer.getState()).toMatchObject({ status: "error", error: { code: "network" } });
  });
});

describe("listening history", () => {
  const listen = async () => {
    const engine = new FakeAudioEngine();
    const record = vi.fn();
    const player = createPlayer(
      engine,
      async () => ({ url: "u", mimeType: "audio/webm" }),
      undefined,
      undefined,
      record,
    ).usePlayer;
    player.getState().playQueue(tracks, 0);
    await flush();
    /** Plays from where it is up to `sec`, a second at a time. */
    const playTo = (sec: number) => {
      for (let at = engine.position; at <= sec; at++) {
        engine.position = at;
        engine.emit("timeupdate");
      }
    };
    const sent = () => record.mock.calls.map(([p]) => [p.track.videoId, p.listenedSec, p.finished]);
    return { engine, player, record, playTo, sent };
  };

  it("records a listen once past half, and again when it ends", async () => {
    const t = await listen();
    t.playTo(50);
    expect(t.sent()).toEqual([]);
    t.playTo(51);
    expect(t.sent()).toEqual([["a", 51, false]]);
    t.playTo(100);
    t.engine.emit("ended");
    expect(t.sent()).toEqual([
      ["a", 51, false],
      ["a", 100, true],
    ]);
    expect(t.record.mock.calls[0][0].startedAt).toBe(t.record.mock.calls[1][0].startedAt);
  });

  it("records a skip with what was really heard, not what was sought over", async () => {
    const t = await listen();
    t.playTo(10);
    t.player.getState().seek(90);
    t.playTo(95);
    t.player.getState().next();
    expect(t.sent()).toEqual([["a", 15, false]]);
  });

  it("does not record a Track that never played", async () => {
    const t = await listen();
    t.player.getState().next();
    await flush();
    t.player.getState().next();
    expect(t.sent()).toEqual([]);
  });

  it("counts each round of repeat one", async () => {
    const t = await listen();
    t.player.getState().cycleRepeat();
    t.player.getState().cycleRepeat();
    for (let round = 0; round < 2; round++) {
      t.playTo(100);
      t.engine.emit("ended");
    }
    expect(t.sent().filter(([, , finished]) => finished)).toHaveLength(2);
  });
});

describe("several Queues", () => {
  const extra = (id: string): Track => ({ ...tracks[0], videoId: id });
  const open = async () => {
    const t = setup();
    t.state().playQueue(tracks, 0);
    await flush();
    return t;
  };
  const playTo = (t: ReturnType<typeof setup>, sec: number) => {
    t.engine.position = sec;
    t.engine.emit("timeupdate");
  };

  it("keeps each Queue's place, Shuffle and Repeat, and keeps playing across a switch", async () => {
    const t = await open();
    const first = t.state().activeQueue;
    t.state().next();
    await flush();
    t.state().cycleRepeat();
    playTo(t, 42);
    t.state().newQueue();
    expect(t.state().status).toBe("idle");
    expect(t.state().queue.repeat).toBe("off");
    const second = t.state().activeQueue;
    t.state().playQueue([extra("x")]);
    await flush();
    playTo(t, 7);
    t.state().switchQueue(first);
    await flush();
    expect(t.current()).toBe("b");
    expect(t.state().queue.repeat).toBe("all");
    expect([t.engine.url, t.engine.position, t.state().status]).toEqual(["u:b", 42, "playing"]);
    t.state().switchQueue(second);
    await flush();
    expect([t.engine.url, t.engine.position]).toEqual(["u:x", 7]);
  });

  it("stays paused across a switch and loads only when played", async () => {
    const t = await open();
    const first = t.state().activeQueue;
    playTo(t, 30);
    t.state().newQueue();
    t.state().toggle();
    t.resolve.mockClear();
    t.state().switchQueue(first);
    await flush();
    expect(t.state().status).toBe("paused");
    expect(t.progress.getState().positionSec).toBe(30);
    expect(t.resolve).not.toHaveBeenCalled();
    t.state().seek(55);
    t.state().toggle();
    await flush();
    expect([t.engine.url, t.engine.position, t.state().status]).toEqual(["u:a", 55, "playing"]);
  });

  it("holds ten at most and never none", async () => {
    const t = await open();
    for (let i = 0; i < 12; i++) t.state().newQueue();
    expect(t.state().queues).toHaveLength(10);
    for (const { id } of t.state().queues) t.state().deleteQueue(id);
    expect(t.state().queues).toHaveLength(1);
  });

  it("deleting the Queue that plays moves to its neighbour", async () => {
    const t = await open();
    const first = t.state().activeQueue;
    t.state().newQueue();
    t.state().playQueue([extra("x")]);
    await flush();
    t.state().deleteQueue(t.state().activeQueue);
    await flush();
    expect(t.state().activeQueue).toBe(first);
    expect(t.current()).toBe("a");
    expect(t.state().queues).toHaveLength(1);
  });
});

describe("the next Track, prepared ahead", () => {
  /** An engine that can carry straight on into what it was given. */
  class Gapless extends FakeAudioEngine {
    prepared: string | null = null;
    loads = 0;
    load(url: string) {
      super.load(url);
      this.loads++;
      this.prepared = null;
    }
    fade = 0;
    prepare(url: string | null, transition?: { crossfade: number }) {
      this.prepared = url;
      this.fade = transition?.crossfade ?? 0;
    }
    /** Carries on into the prepared stream, as the native engine does by itself. */
    advance() {
      this.url = this.prepared!;
      this.prepared = null;
      this.position = 0;
      this.emit("advanced", this.url);
    }
  }
  const open = async (skip: string[] = []) => {
    const engine = new Gapless();
    const record = vi.fn();
    const player = createPlayer(
      engine,
      async (id) => ({ url: `u:${id}`, mimeType: "audio/webm" }),
      undefined,
      (t) => skip.includes(t.videoId),
      record,
    ).usePlayer;
    const state = () => player.getState();
    state().playQueue(tracks, 0);
    await flush();
    const playTo = async (sec: number) => {
      for (let at = engine.position + 1; at <= sec; at++) {
        engine.position = at;
        engine.emit("timeupdate");
      }
      await flush();
    };
    const current = () => currentTrack(state().queue)?.videoId;
    return { engine, record, state, playTo, current, skip };
  };

  it("is prepared past halfway and taken over without a load", async () => {
    const t = await open();
    await t.playTo(30);
    expect(t.engine.prepared).toBeNull();
    await t.playTo(99);
    expect(t.engine.prepared).toBe("u:b");
    t.engine.advance();
    expect([t.current(), t.state().status, t.engine.loads]).toEqual(["b", "playing", 1]);
    // The one before was heard to its end.
    expect(t.record.mock.calls.at(-1)![0]).toMatchObject({ track: { videoId: "a" }, finished: true });
  });

  it("follows changes to the Queue made after it was prepared", async () => {
    const t = await open();
    await t.playTo(60);
    t.state().playNext({ ...tracks[0], videoId: "x" });
    await flush();
    expect(t.engine.prepared).toBe("u:x");
    t.state().removeAt(1);
    await flush();
    expect(t.engine.prepared).toBe("u:b");
    t.state().jumpTo(2);
    await flush();
    await t.playTo(60);
    // The last Track of the Queue: nothing follows it, until Repeat does.
    expect(t.engine.prepared).toBeNull();
    t.state().cycleRepeat();
    await flush();
    expect(t.engine.prepared).toBe("u:a");
    t.state().cycleRepeat();
    await flush();
    expect(t.engine.prepared).toBe("u:c");
    t.engine.advance();
    expect(t.current()).toBe("c");
  });

  it("follows Shuffle and passes over what is blocked", async () => {
    const t = await open(["b"]);
    await t.playTo(60);
    expect(t.engine.prepared).toBe("u:c");
    t.skip.length = 0;
    await t.playTo(61);
    expect(t.engine.prepared).toBe("u:b");
    vi.spyOn(Math, "random").mockReturnValue(0);
    t.state().toggleShuffle();
    await flush();
    const { order, items, position } = t.state().queue;
    expect(t.engine.prepared).toBe(`u:${items[order[position + 1]].videoId}`);
    vi.restoreAllMocks();
  });

  it("loads the right Track if the engine carried on into a stale one", async () => {
    const t = await open();
    await t.playTo(60);
    const stale = t.engine.prepared!;
    t.state().playNext({ ...tracks[0], videoId: "x" });
    // The engine moved on before it heard of the change.
    t.engine.prepared = stale;
    t.engine.advance();
    await flush();
    expect([t.current(), t.engine.url, t.state().status]).toEqual(["x", "u:x", "playing"]);
  });
  it("shows the source of the Track the engine carried on into", async () => {
    const t = await open();
    await t.playTo(60);
    t.engine.advance();
    expect(t.state().stream?.url).toBe("u:b");
  });

  it("stays prepared on this computer across a phone taking the sound, which is told nothing of it", async () => {
    const local = new Gapless();
    const phone = new FakeAudioEngine();
    const prepare = vi.spyOn(local, "prepare");
    const output = new OutputEngine(local);
    const player = createPlayer(output, async (id) => ({ url: `u:${id}`, mimeType: "audio/webm" })).usePlayer;
    player.getState().playQueue(tracks, 0);
    await flush();
    local.position = 60;
    local.emit("timeupdate");
    await flush();
    expect(local.prepared).toBe("u:b");
    output.use(phone);
    expect(local.prepared).toBeNull();
    expect(phone.url).toBe("u:a");
    output.use();
    expect(local.prepared).toBe("u:b");
    expect(prepare).toHaveBeenCalledTimes(3);
  });

  it("carries straight on into what Autoplay added", async () => {
    const engine = new Gapless();
    const record = vi.fn();
    const player = createPlayer(
      engine,
      async (id) => ({ url: `u:${id}`, mimeType: "audio/webm" }),
      undefined,
      undefined,
      record,
      undefined,
      async () => [{ ...tracks[0], videoId: "x" }],
    ).usePlayer;
    player.getState().playQueue([tracks[0]], 0);
    await flush();
    engine.position = 60;
    engine.emit("timeupdate");
    await flush();
    await flush();
    expect(engine.prepared).toBe("u:x");
    engine.advance();
    expect(currentTrack(player.getState().queue)?.videoId).toBe("x");
    expect(engine.loads).toBe(1);
  });
});

describe("crossfade", () => {
  const onAlbum = (videoId: string, album?: string): Track => ({
    ...tracks[0],
    videoId,
    ...(album && { album: { browseId: album, title: album } }),
  });

  it("is asked for, except between Tracks that follow each other on an Album", async () => {
    const engine = new FakeAudioEngine();
    const prepare = vi.fn();
    Object.assign(engine, { prepare });
    let seconds = 6;
    const player = createPlayer(
      engine,
      async (id) => ({ url: `u:${id}`, mimeType: "audio/webm" }),
      undefined,
      undefined,
      undefined,
      () => ({ crossfade: seconds, autoMix: true }),
    ).usePlayer;
    const prepared = async (queue: Track[], at = 0) => {
      player.getState().playQueue(queue, at);
      await flush();
      engine.position = 60;
      engine.emit("timeupdate");
      await flush();
      return prepare.mock.calls.at(-1)![1];
    };
    const straight = { crossfade: 0, autoMix: false };
    expect(await prepared([onAlbum("a", "X"), onAlbum("b", "X")])).toEqual(straight);
    expect(await prepared([onAlbum("a", "X"), onAlbum("b", "Y")])).toEqual({ crossfade: 6, autoMix: true });
    expect(await prepared([onAlbum("a"), onAlbum("b")])).toEqual({ crossfade: 6, autoMix: true });
    // A change of the setting is heard at the next Track change.
    seconds = 3;
    engine.emit("timeupdate");
    await flush();
    expect(prepare.mock.calls.at(-1)![1].crossfade).toBe(3);
  });
});

describe("bookmarks", () => {
  function marked() {
    const engine = new FakeAudioEngine();
    const bookmark = {
      startOf: vi.fn((track: Track) => (track.videoId === "pod:b" ? 40 : 0)),
      tick: vi.fn(),
      finished: vi.fn(),
      flush: vi.fn(),
    };
    const prepare = vi.fn();
    Object.assign(engine, { prepare });
    const player = createPlayer(
      engine,
      async (id: string) => ({ url: `u:${id}`, mimeType: "audio/mpeg" }),
      vi.fn(),
      undefined,
      undefined,
      () => ({ crossfade: 8, autoMix: false }),
      undefined,
      bookmark,
    );
    const items = ["pod:a", "pod:b"].map((id) => ({ videoId: id, title: id, artists: [], durationSec: 100 }));
    return { engine, bookmark, prepare, items, ...player };
  }

  it("starts where a Track was left, and says how far it got", async () => {
    const { engine, bookmark, usePlayer, items } = marked();
    usePlayer.getState().playQueue(items, 1);
    await flush();
    engine.emit("loadedmetadata");
    expect(engine.position).toBe(40);
    engine.position = 60;
    engine.emit("timeupdate");
    expect(bookmark.tick).toHaveBeenLastCalledWith(items[1], 60);
    usePlayer.getState().toggle();
    expect(bookmark.flush).toHaveBeenCalled();
  });

  it("marks the end, and does not hand over a Track that goes on midway", async () => {
    const { engine, bookmark, prepare, usePlayer, items } = marked();
    usePlayer.getState().playQueue(items);
    await flush();
    engine.position = 95;
    engine.emit("timeupdate");
    await flush();
    await flush();
    expect(prepare).not.toHaveBeenCalledWith("u:pod:b", expect.anything());
    engine.emit("ended");
    expect(bookmark.finished).toHaveBeenCalledWith(items[0]);
    await flush();
    expect(engine.url).toBe("u:pod:b");
  });
});
