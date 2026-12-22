import { beforeEach, describe, expect, it, vi } from "vitest";
import type { Track } from "../lib/api";
import { currentTrack } from "../lib/queue";
import type { AudioEngine, EngineEvent } from "./engine";
import { useBlocks } from "../lib/blocks";
import { useSettings } from "../stores/settings";
import { useBlend } from "./jamState";
import { connectJam, useJam, type JamEvent, type Playback, type Room } from "./jam";
import { createPlayer } from "./store";

const invoke = vi.hoisted(() => vi.fn(async () => null));
vi.mock("@tauri-apps/api/core", () => ({ invoke, isTauri: () => false, convertFileSrc: (p: string) => p }));

class FakeAudioEngine implements AudioEngine {
  url = "";
  loads = 0;
  playing = false;
  position = 0;
  private handlers = new Map<EngineEvent, () => void>();
  load(url: string) {
    this.url = url;
    this.loads++;
    this.position = 0;
  }
  async play() {
    this.playing = true;
    this.handlers.get("playing")?.();
  }
  pause() {
    this.playing = false;
  }
  seek(sec: number) {
    this.position = sec;
  }
  setVolume() {}
  setMuted() {}
  getPosition() {
    return this.position;
  }
  getDuration() {
    return 100;
  }
  getError() {
    return "";
  }
  on(event: EngineEvent, handler: () => void) {
    this.handlers.set(event, handler);
  }
}

const track = (id: string): Track => ({ videoId: id, title: id, artists: [], durationSec: 100 });
const flush = () => new Promise((r) => setTimeout(r, 0));

function setup() {
  const engine = new FakeAudioEngine();
  const player = createPlayer(engine, async (id) => ({ url: `u:${id}`, mimeType: "audio/webm" }));
  let fromRust: (event: JamEvent) => void = () => {};
  const bridge = {
    listen: (handler: typeof fromRust) => void (fromRust = handler),
    publish: vi.fn(async (_: Playback) => {}),
    add: vi.fn(async (_: Track, _next: boolean) => {}),
  };
  connectJam(player, () => engine.getPosition(), bridge);
  const state = () => player.usePlayer.getState();
  const current = () => currentTrack(state().queue)?.videoId;
  const room = async (playback: Partial<Playback>) => {
    const full: Room = {
      host: "An",
      permission: "add",
      guests: ["Bo"],
      playback: { track: track("a"), upNext: [track("b")], playing: true, positionSec: 0, speed: 1, ...playback },
    };
    fromRust({ type: "room", room: full });
    await flush();
  };
  return { engine, player, state, current, room, bridge, rust: (e: JamEvent) => fromRust(e) };
}

beforeEach(() => {
  useJam.setState({ role: null, speed: null, filtered: null });
  useBlocks.setState({ blocks: [] });
  useSettings.setState({ playbackSpeed: 100 });
});

describe("Jam host", () => {
  it("tells the room on a new Track, a pause and a seek, not every tick", async () => {
    const t = setup();
    useJam.setState({ role: "host" });
    t.state().playQueue([track("a"), track("b")]);
    await flush();
    expect(t.bridge.publish).toHaveBeenLastCalledWith({
      track: track("a"),
      upNext: [track("b")],
      playing: true,
      positionSec: 0,
      speed: 1,
    });
    const count = t.bridge.publish.mock.calls.length;
    t.player.useProgress.setState({ positionSec: 1 });
    expect(t.bridge.publish).toHaveBeenCalledTimes(count);
    t.state().seek(50);
    expect(t.bridge.publish).toHaveBeenLastCalledWith(expect.objectContaining({ positionSec: 50 }));
    t.state().toggle();
    expect(t.bridge.publish).toHaveBeenLastCalledWith(expect.objectContaining({ playing: false }));
  });

  it("tells a new room what is already playing", async () => {
    const t = setup();
    t.state().playQueue([track("a")]);
    await flush();
    useJam.setState({ role: "host", invite: null });
    useJam.setState({ invite: { code: "c", link: "l" } });
    expect(t.bridge.publish).toHaveBeenLastCalledWith(expect.objectContaining({ track: track("a") }));
  });

  it("tells the room its speed, and counts on at it", async () => {
    vi.useFakeTimers({ toFake: ["Date"] });
    const t = setup();
    useJam.setState({ role: "host" });
    t.state().playQueue([track("a")]);
    await flush();
    useSettings.setState({ playbackSpeed: 200 });
    expect(t.bridge.publish).toHaveBeenLastCalledWith(expect.objectContaining({ speed: 2 }));
    const count = t.bridge.publish.mock.calls.length;
    // Eight seconds later the Track is sixteen on: that is not a seek.
    vi.setSystemTime(Date.now() + 8000);
    t.engine.position = 16;
    t.player.useProgress.setState({ positionSec: 16 });
    expect(t.bridge.publish).toHaveBeenCalledTimes(count);
    vi.useRealTimers();
  });

  it("adds what a guest was allowed to add", async () => {
    const t = setup();
    useJam.setState({ role: "host" });
    t.state().playQueue([track("a"), track("b")]);
    t.rust({ type: "request", from: "Bo", track: track("z"), next: true });
    t.rust({ type: "request", from: "Bo", track: track("y"), next: false });
    expect(t.state().queue.order.map((i) => t.state().queue.items[i].videoId)).toEqual(["a", "z", "b", "y"]);
  });
});

describe("Jam guest", () => {
  it("follows the host's Track, position and pause", async () => {
    const t = setup();
    useJam.setState({ role: "guest" });
    await t.room({ positionSec: 30 });
    expect(t.current()).toBe("a");
    expect(t.engine.playing).toBe(true);
    expect(t.engine.position).toBeCloseTo(30, 0);
    await t.room({ positionSec: 31, playing: false });
    expect(t.state().status).toBe("paused");
    await t.room({ track: track("b"), upNext: [], positionSec: 0, playing: false });
    expect(t.current()).toBe("b");
    expect(t.state().status).toBe("paused");
    await t.room({ track: track("b"), upNext: [], positionSec: 60 });
    expect(t.engine.playing).toBe(true);
    expect(t.engine.position).toBeCloseTo(60, 0);
  });

  it("plays at the host's speed, and counts on at it", async () => {
    vi.useFakeTimers({ toFake: ["Date"] });
    const t = setup();
    useJam.setState({ role: "guest" });
    const loaded = t.room({ positionSec: 30, speed: 2 });
    vi.setSystemTime(Date.now() + 10_000);
    await loaded;
    expect(useJam.getState().speed).toBe(2);
    expect(t.engine.position).toBeCloseTo(50, 0);
    t.rust({ type: "ended" });
    expect(useJam.getState().speed).toBeNull();
    vi.useRealTimers();
  });

  it("does not play a filtered Track, nor load it again and again", async () => {
    const t = setup();
    useJam.setState({ role: "guest" });
    await t.room({});
    useBlocks.setState({ blocks: [{ kind: "track", id: "c", name: "c", until: null }] });
    const loads = t.engine.loads;
    await t.room({ track: track("c"), upNext: [track("b")], positionSec: 20 });
    await t.room({ track: track("c"), upNext: [track("b")], positionSec: 30 });
    expect(t.engine.loads).toBe(loads);
    expect(t.engine.playing).toBe(false);
    expect(useJam.getState().filtered).toBe("c");
    await t.room({ track: track("b"), upNext: [], positionSec: 0 });
    expect(t.current()).toBe("b");
    expect(t.engine.playing).toBe(true);
    expect(useJam.getState().filtered).toBeNull();
  });

  it("sends additions to the host, and gets its own Queue back on leaving", async () => {
    const t = setup();
    useJam.setState({ role: "guest" });
    await t.room({});
    t.state().addToQueue(track("z"));
    t.state().playNext(track("y"));
    expect(t.bridge.add.mock.calls).toEqual([
      [track("z"), false],
      [track("y"), true],
    ]);
    expect(t.state().queue.items.map((x) => x.videoId)).toEqual(["a", "b"]);
    t.rust({ type: "ended" });
    expect(useJam.getState().role).toBeNull();
    t.state().addToQueue(track("z"));
    expect(t.state().queue.items).toHaveLength(3);
    expect(t.bridge.add).toHaveBeenCalledTimes(2);
  });
});

describe("Blend", () => {
  it("keeps the offer until someone comes or goes, and the result after", () => {
    const t = setup();
    useJam.setState({ role: "host" });
    useBlend.setState({ asked: false, offer: null, result: null });
    t.rust({ type: "blendOffer", from: "Bo" });
    expect(useBlend.getState().offer).toBe("Bo");
    t.rust({ type: "guests", guests: [] });
    expect(useBlend.getState().offer).toBeNull();
    useBlend.setState({ asked: true });
    const blend = { score: 50, names: ["An", "Bo"] as [string, string], tracks: [track("m")] };
    t.rust({ type: "blend", blend });
    expect(useBlend.getState()).toMatchObject({ asked: false, result: blend });
  });
});
