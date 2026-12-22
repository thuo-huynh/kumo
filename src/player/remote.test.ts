import { beforeEach, describe, expect, it, vi } from "vitest";
import type { Track } from "../lib/api";
import { currentTrack } from "../lib/queue";
import type { AudioEngine, EngineEvent } from "./engine";
import { OutputEngine, type DeskAudio } from "./outputs";
import { connectRemote, useRemoteOutput, type DeskEvent } from "./remote";
import { createPlayer } from "./store";

class FakeAudioEngine implements AudioEngine {
  url = "";
  playing = false;
  position = 0;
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
  emit(event: EngineEvent) {
    this.handlers.get(event)?.();
  }
}

const tracks: Track[] = ["a", "b", "c"].map((id) => ({ videoId: id, title: id, artists: [], durationSec: 100 }));
const flush = () => new Promise((r) => setTimeout(r, 0));

beforeEach(() => useRemoteOutput.setState({ name: null, clients: 0 }));

async function setup() {
  const local = new FakeAudioEngine();
  const output = new OutputEngine(local);
  const player = createPlayer(output, async (id) => ({ url: `u:${id}`, mimeType: "audio/webm" }));
  let fromRust: (event: DeskEvent) => void = () => {};
  const sent: DeskAudio[] = [];
  const bridge = {
    listen: (handler: typeof fromRust) => void (fromRust = handler),
    publish: vi.fn(async () => {}),
    audio: vi.fn(async (message: DeskAudio) => void sent.push(message)),
  };
  connectRemote(player, output, bridge);
  player.usePlayer.getState().playQueue(tracks);
  await flush();
  const state = () => player.usePlayer.getState();
  const lastLoad = () => sent.filter((m) => m.type === "load").at(-1)!;
  const report = (event: EngineEvent, position: number) =>
    fromRust({ type: "audio", event, position, duration: 100, loadId: lastLoad().loadId });
  return { local, output, player, state, sent, bridge, report, lastLoad, rust: (e: DeskEvent) => fromRust(e) };
}

describe("on a phone", () => {
  it("plays at the chosen speed, also when it is changed there", async () => {
    const t = await setup();
    t.output.setSpeed(1.5);
    t.rust({ type: "output", name: "iPhone", keepPlaying: true });
    expect(t.sent).toContainEqual({ type: "speed", speed: 1.5 });
    t.output.setSpeed(1);
    expect(t.sent.at(-1)).toEqual({ type: "speed", speed: 1 });
  });

  it("tries again from where it was", async () => {
    const t = await setup();
    t.rust({ type: "output", name: "iPhone", keepPlaying: true });
    t.report("playing", 0);
    t.report("timeupdate", 61);
    t.report("error", 0);
    expect(t.state().status).toBe("error");
    t.state().retry();
    await flush();
    expect(t.sent.slice(-3)).toContainEqual({ type: "seek", position: 61 });
  });
});

describe("play on a phone and back", () => {
  it("keeps the Track, the position and playing", async () => {
    const t = await setup();
    t.local.position = 40;
    t.rust({ type: "output", name: "iPhone", keepPlaying: true });
    expect(t.local.playing).toBe(false);
    expect(t.sent.filter((m) => m.type !== "volume")).toEqual([
      { type: "load", url: "u:a", loadId: expect.any(Number) },
      { type: "seek", position: 40 },
      { type: "play" },
    ]);
    expect(useRemoteOutput.getState().name).toBe("iPhone");

    t.report("timeupdate", 55);
    expect(t.player.useProgress.getState().positionSec).toBe(55);
    t.rust({ type: "output", name: null, keepPlaying: true });
    expect(t.local.url).toBe("u:a");
    expect(t.local.position).toBe(55);
    expect(t.local.playing).toBe(true);
    expect(t.state().status).toBe("playing");
  });

  it("stays paused across the move, and pauses when the phone is lost", async () => {
    const t = await setup();
    t.state().toggle();
    t.local.position = 10;
    t.rust({ type: "output", name: "Android", keepPlaying: true });
    expect(t.sent.some((m) => m.type === "play")).toBe(false);
    expect(t.state().status).toBe("paused");
    t.state().toggle();
    t.report("playing", 20);
    t.rust({ type: "output", name: null, keepPlaying: false });
    expect(t.state().status).toBe("paused");
    expect(t.local.playing).toBe(false);
    expect(t.local.position).toBe(20);
  });

  it("moves on when the phone finishes a Track and ignores the silent computer", async () => {
    const t = await setup();
    t.rust({ type: "output", name: "iPhone", keepPlaying: true });
    t.local.emit("ended");
    expect(currentTrack(t.state().queue)?.videoId).toBe("a");
    t.report("ended", 100);
    await flush();
    expect(currentTrack(t.state().queue)?.videoId).toBe("b");
    expect(t.lastLoad().url).toBe("u:b");
    expect(t.local.playing).toBe(false);
  });
});

describe("commands from a phone", () => {
  it("call Player actions", async () => {
    const t = await setup();
    const run = (command: Extract<DeskEvent, { type: "command" }>["command"]) => t.rust({ type: "command", command });
    run({ type: "play" });
    expect(t.state().status).toBe("playing");
    run({ type: "pause" });
    expect(t.state().status).toBe("paused");
    run({ type: "seek", position: 30 });
    expect(t.local.position).toBe(30);
    run({ type: "volume", volume: 0.5 });
    expect(t.state().volume).toBe(0.5);
    run({ type: "jump", position: 2 });
    await flush();
    expect(currentTrack(t.state().queue)?.videoId).toBe("c");
    run({ type: "previous" });
    await flush();
    expect(currentTrack(t.state().queue)?.videoId).toBe("b");
  });

  it("publishes the Player only while a phone page is open", async () => {
    const t = await setup();
    expect(t.bridge.publish).not.toHaveBeenCalled();
    t.rust({ type: "clients", count: 1 });
    expect(t.bridge.publish).toHaveBeenLastCalledWith(
      expect.objectContaining({
        status: "playing",
        track: expect.objectContaining({ title: "a" }),
        upNext: [
          { position: 1, title: "b", artists: [] },
          { position: 2, title: "c", artists: [] },
        ],
      }),
    );
  });
});
