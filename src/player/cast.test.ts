import { beforeEach, describe, expect, it, vi } from "vitest";
import type { Track } from "../lib/api";
import { currentTrack } from "../lib/queue";
import { cast, connectCast, useCast, type CastBridge, type CastEvent, type CastTrack } from "./cast";
import type { AudioEngine, EngineEvent } from "./engine";
import { OutputEngine, type DeskAudio } from "./outputs";
import { useRemoteOutput } from "./remote";
import { createPlayer } from "./store";

class FakeAudioEngine implements AudioEngine {
  url = "";
  playing = false;
  position = 0;
  volume = 1;
  private handlers = new Map<EngineEvent, () => void>();
  load(url: string) {
    this.url = url;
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
  setVolume(volume: number) {
    this.volume = volume;
  }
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

const tracks: Track[] = ["a", "b"].map((id) => ({ videoId: id, title: id, artists: ["x"], durationSec: 100 }));
const flush = () => new Promise((r) => setTimeout(r, 0));
const speaker = { id: "cast:1", name: "Speaker", kind: "chromecast" as const };

beforeEach(() => {
  useCast.setState({ name: null, connecting: null, lost: null });
  useRemoteOutput.setState({ name: null, clients: 0 });
});

async function setup() {
  const local = new FakeAudioEngine();
  const output = new OutputEngine(local);
  const player = createPlayer(output, async (id) => ({ url: `u:${id}`, mimeType: "audio/webm" }));
  let fromRust: (event: CastEvent) => void = () => {};
  const sent: { session: number; message: DeskAudio; track?: CastTrack }[] = [];
  let sessions = 0;
  const bridge: CastBridge = {
    listen: (handler) => void (fromRust = handler),
    discover: async () => [speaker],
    connect: vi.fn(async () => ({ session: ++sessions, name: "Speaker", volume: 0.3 })),
    disconnect: vi.fn(async () => {}),
    audio: async (session, message, track) => void sent.push({ session, message, track }),
  };
  connectCast(player, output, bridge);
  player.usePlayer.getState().playQueue(tracks);
  await flush();
  const state = () => player.usePlayer.getState();
  const messages = () => sent.map((s) => s.message);
  const report = (event: EngineEvent, position: number, session = sessions) => {
    const load = messages()
      .filter((m) => m.type === "load")
      .at(-1)!;
    fromRust({ type: "audio", session, event, position, duration: 100, loadId: load.loadId });
  };
  return { local, player, state, sent, messages, bridge, report, rust: (e: CastEvent) => fromRust(e) };
}

describe("casting", () => {
  it("moves the Track and position to the device without touching its volume", async () => {
    const t = await setup();
    t.local.position = 40;
    await cast.start(speaker);
    expect(t.local.playing).toBe(false);
    expect(t.messages()).toEqual([
      { type: "load", url: "u:a", loadId: expect.any(Number) },
      { type: "seek", position: 40 },
      { type: "play" },
      // The device's own volume, which the Player now shows.
      { type: "volume", volume: 0.3, muted: false },
      { type: "volume", volume: 0.3, muted: false },
    ]);
    expect(t.sent[0].track).toEqual({ title: "a", artists: ["x"], cover: undefined, durationSec: 100 });
    expect(t.state().volume).toBe(0.3);
    expect(useCast.getState().name).toBe("Speaker");
  });

  it("comes back playing from the same place when stopped", async () => {
    const t = await setup();
    await cast.start(speaker);
    t.report("timeupdate", 55);
    cast.stop();
    expect(t.local.position).toBe(55);
    expect(t.local.playing).toBe(true);
    expect(t.local.volume).toBe(1);
    expect(t.state().volume).toBe(1);
    expect(t.bridge.disconnect).toHaveBeenCalledWith(1);
  });

  it("keeps the position, stays quiet and offers to go on here when the device is lost", async () => {
    const t = await setup();
    await cast.start(speaker);
    t.report("timeupdate", 62);
    t.rust({ type: "lost", session: 1 });
    expect(t.state().status).toBe("paused");
    expect(t.local.playing).toBe(false);
    expect(t.local.position).toBe(62);
    expect(t.local.volume).toBe(1);
    expect(useCast.getState()).toMatchObject({ name: null, lost: "Speaker" });
    t.state().toggle();
    expect(t.local.playing).toBe(true);
    expect(t.local.position).toBe(62);
  });

  it("goes on to the next Track on the device", async () => {
    const t = await setup();
    await cast.start(speaker);
    t.report("ended", 100);
    await flush();
    expect(currentTrack(t.state().queue)?.videoId).toBe("b");
    expect(t.sent.filter((s) => s.message.type === "load").at(-1)).toMatchObject({
      message: { url: "u:b" },
      track: { title: "b" },
    });
    expect(t.local.playing).toBe(false);
  });

  it("ignores a session that is over and gives way to a phone", async () => {
    const t = await setup();
    await cast.start(speaker);
    await cast.start(speaker);
    t.rust({ type: "lost", session: 1 });
    expect(useCast.getState().name).toBe("Speaker");
    useRemoteOutput.setState({ name: "iPhone" });
    await flush();
    expect(useCast.getState().name).toBeNull();
    expect(t.bridge.disconnect).toHaveBeenLastCalledWith(2);
  });

  it("is given up when a phone takes the sound while the device is being reached", async () => {
    const t = await setup();
    let connected = (_: { session: number; name: string; volume: number }) => {};
    t.bridge.connect = () => new Promise((done) => (connected = done));
    const started = cast.start(speaker);
    useRemoteOutput.setState({ name: "iPhone" });
    await flush();
    connected({ session: 7, name: "Speaker", volume: 0.3 });
    await started;
    expect(useCast.getState()).toMatchObject({ name: null, connecting: null });
    expect(t.bridge.disconnect).toHaveBeenCalledWith(7);
    expect(t.messages()).toEqual([]);
  });
});
