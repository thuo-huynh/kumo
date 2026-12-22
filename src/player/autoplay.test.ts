import { describe, expect, it, vi } from "vitest";
import type { Track } from "../lib/api";
import { currentTrack } from "../lib/queue";
import type { AudioEngine, EngineEvent } from "./engine";
import { createPlayer } from "./store";

class FakeAudioEngine implements AudioEngine {
  url = "";
  position = 0;
  duration = 100;
  private handlers = new Map<EngineEvent, () => void>();
  load(url: string) {
    this.url = url;
    this.position = 0;
  }
  async play() {
    this.emit("playing");
  }
  pause() {}
  seek(sec: number) {
    this.position = sec;
  }
  setVolume() {}
  setMuted() {}
  getPosition() {
    return this.position;
  }
  getDuration() {
    return this.duration;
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

const track = (id: string): Track => ({ videoId: id, title: id, artists: [], durationSec: 100 });
const flush = () => new Promise((r) => setTimeout(r, 0));

async function setup(similar: (seed: Track, exclude: string[]) => Promise<Track[]>, skip = (_: Track) => false) {
  const engine = new FakeAudioEngine();
  const resolve = vi.fn(async (id: string) => ({ url: `u:${id}`, mimeType: "audio/webm" }));
  const suggest = vi.fn(similar);
  const { usePlayer } = createPlayer(engine, resolve, () => {}, skip, () => {}, undefined, suggest);
  const state = () => usePlayer.getState();
  const ids = () => state().queue.order.map((i) => state().queue.items[i].videoId);
  const current = () => currentTrack(state().queue)?.videoId;
  const half = () => {
    engine.position = 60;
    engine.emit("timeupdate");
  };
  const end = async () => {
    engine.emit("ended");
    await flush();
  };
  state().playQueue([track("a"), track("b")]);
  await flush();
  return { engine, suggest, state, ids, current, half, end };
}

describe("Autoplay", () => {
  it("adds similar Tracks half way through the last one, once", async () => {
    const t = await setup(async () => [track("x"), track("y")]);
    t.half();
    expect(t.suggest).not.toHaveBeenCalled();
    await t.end();
    t.half();
    t.half();
    await flush();
    expect(t.suggest).toHaveBeenCalledTimes(1);
    expect(t.suggest.mock.calls[0]).toEqual([track("b"), ["a", "b"]]);
    expect(t.ids()).toEqual(["a", "b", "x", "y"]);
    await t.end();
    expect(t.current()).toBe("x");
    expect(t.engine.url).toBe("u:x");
  });

  it("asks when the Queue ends if nothing was added yet, and carries on", async () => {
    const t = await setup(async () => [track("x")]);
    await t.end();
    await t.end();
    expect(t.current()).toBe("x");
    expect(t.state().status).toBe("playing");
  });

  it("leaves the Queue as it was when the source fails, and tries again next time", async () => {
    const t = await setup(async () => Promise.reject(new Error("offline")));
    await t.end();
    t.half();
    await flush();
    await t.end();
    expect(t.ids()).toEqual(["a", "b"]);
    expect(t.state().status).toBe("paused");
    expect(t.state().error).toBeNull();
    expect(t.suggest).toHaveBeenCalledTimes(2);
  });

  it("carries on when all that is left of the Queue is skipped", async () => {
    const t = await setup(async () => [track("x")], (s) => s.videoId === "b");
    t.half();
    await flush();
    expect(t.ids()).toEqual(["a", "b", "x"]);
    await t.end();
    expect(t.current()).toBe("x");
    expect(t.state().status).toBe("playing");
  });

  it("asks at the end too when all that is left is skipped", async () => {
    const t = await setup(async () => [track("x")], (s) => s.videoId === "b");
    await t.end();
    expect(t.current()).toBe("x");
  });

  it("is not asked with Repeat on", async () => {
    const t = await setup(async () => [track("x")]);
    t.state().cycleRepeat();
    await t.end();
    t.half();
    await t.end();
    expect(t.suggest).not.toHaveBeenCalled();
    expect(t.current()).toBe("a");
  });

  it("does not add to a Queue that was replaced while it was asking", async () => {
    let answer = (_: Track[]) => {};
    const t = await setup(() => new Promise<Track[]>((done) => (answer = done)));
    await t.end();
    await t.end();
    expect(t.state().status).toBe("loading");
    t.state().playQueue([track("c")]);
    await flush();
    answer([track("x")]);
    await flush();
    expect(t.ids()).toEqual(["c"]);
    expect(t.state().status).toBe("playing");
  });

  it("stays paused when paused while it was asking", async () => {
    let answer = (_: Track[]) => {};
    const t = await setup(() => new Promise<Track[]>((done) => (answer = done)));
    await t.end();
    await t.end();
    t.state().toggle();
    answer([track("x")]);
    await flush();
    expect(t.state().status).toBe("paused");
    expect(t.current()).toBe("b");
  });

  it("passes over suggestions that are to be skipped", async () => {
    const t = await setup(
      async () => [track("x"), track("y")],
      (candidate) => candidate.videoId === "x",
    );
    await t.end();
    await t.end();
    expect(t.ids()).toEqual(["a", "b", "y"]);
    expect(t.current()).toBe("y");
  });
});
