import { describe, expect, it, vi } from "vitest";
import type { AudioEngine } from "./engine";
import { createPreview, usePreview } from "./preview";
import { connectDiscord } from "./discord";
import { OUT, useJam } from "./jamState";
import { connectScrobble } from "./scrobble";
import { connectSponsorBlock } from "./sponsor";
import { createPlayer } from "./store";
import { useSettings } from "../stores/settings";

const flush = () => new Promise((r) => setTimeout(r, 0));
const track = { videoId: "a", title: "a", artists: [], durationSec: 100 };
const fake = (over: object = {}) =>
  new Proxy({ play: async () => {}, getPosition: () => 0, getDuration: () => 100, ...over } as Record<string, unknown>, {
    get: (target, key) => target[key as string] ?? (() => {}),
  }) as unknown as AudioEngine;

describe("preview", () => {
  it("pauses what was playing and resumes it on release", async () => {
    const state = { status: "playing", volume: 1, toggle: vi.fn(() => {
      state.status = state.status === "playing" ? "paused" : "playing";
    }) };
    const load = vi.fn();
    const preview = createPreview(() => fake({ load }), async () => ({ url: "p", mimeType: "" }), () => state);
    await preview.start(track);
    expect(state.status).toBe("paused");
    expect(load).toHaveBeenCalledWith("p");
    preview.stop();
    expect(state.status).toBe("playing");
    state.status = "paused";
    await preview.start(track);
    preview.stop();
    expect(state.status).toBe("paused");
  });

  const setup = (over: object = {}) => {
    const state = { status: "playing", volume: 0.8, muted: false, toggle: vi.fn(() => {
      state.status = state.status === "playing" ? "paused" : "playing";
    }) };
    const levels: number[] = [];
    const audio = { load: vi.fn(), seek: vi.fn(), pause: vi.fn(), setVolume: vi.fn(), ...over };
    const failed = vi.fn();
    const preview = createPreview(() => fake(audio), async () => ({ url: "p", mimeType: "" }), () => state, (x) => levels.push(x) > 0, failed);
    return { state, levels, audio, failed, preview };
  };

  it("fades what was playing out and back in, and starts well into the song", async () => {
    const { state, levels, audio, preview } = setup();
    await preview.start(track);
    expect(state.status).toBe("paused");
    expect(Math.min(...levels)).toBeCloseTo(0);
    expect(levels.at(-1)).toBe(1);
    expect(audio.seek).toHaveBeenCalledWith(35);
    levels.length = 0;
    preview.stop();
    expect(state.status).toBe("playing");
    expect(levels[0]).toBe(0);
    await vi.waitFor(() => expect(levels.at(-1)).toBeCloseTo(1));
  });

  it("goes from one preview to the next without what was playing in between", async () => {
    const { state, preview } = setup();
    await preview.start(track);
    await preview.start({ ...track, videoId: "b" });
    expect(state.toggle).toHaveBeenCalledTimes(1);
    preview.stop();
    expect(state.status).toBe("playing");
  });

  it("leaves what was playing alone when let go of during the fade", async () => {
    const { state, levels, audio, preview } = setup();
    const started = preview.start(track);
    preview.stop();
    expect(levels.at(-1)).toBe(1);
    expect(state.toggle).not.toHaveBeenCalled();
    void started;
    await new Promise((r) => setTimeout(r, 400));
    expect(audio.load).not.toHaveBeenCalled();
    expect(state.status).toBe("playing");
  });

  it("ends when the user plays something, without starting it twice", async () => {
    const { state, preview } = setup();
    await preview.start(track);
    state.status = "loading";
    preview.follow();
    expect(usePreview.getState().track).toBeNull();
    expect(state.toggle).toHaveBeenCalledTimes(1);
  });

  it("says when it cannot be played, and goes on with what was playing", async () => {
    const { state, failed, preview } = setup({ play: () => Promise.reject(new Error("no")) });
    await preview.start(track);
    expect(failed).toHaveBeenCalledWith(track);
    expect(state.status).toBe("playing");
  });
});

describe("SponsorBlock", () => {
  it("seeks past a marked segment only while enabled", async () => {
    const seek = vi.fn();
    const player = createPlayer(fake({ seek }), async () => ({ url: "u", mimeType: "" }));
    let on = true;
    connectSponsorBlock(player, () => on, async () => [{ start: 10, end: 20 }]);
    player.usePlayer.getState().playQueue([track]);
    await flush();
    player.useProgress.setState({ positionSec: 12, durationSec: 100 });
    expect(seek).toHaveBeenCalledWith(20);
    seek.mockClear();
    on = false;
    player.useProgress.setState({ positionSec: 13, durationSec: 100 });
    expect(seek).not.toHaveBeenCalled();
  });

  it("is not asked about a Track that is not on YouTube", async () => {
    const fetch = vi.fn(async () => []);
    const player = createPlayer(fake({}), async () => ({ url: "u", mimeType: "" }));
    connectSponsorBlock(player, () => true, fetch);
    player.usePlayer.getState().playQueue([{ ...track, videoId: "local:1" }]);
    await flush();
    expect(fetch).not.toHaveBeenCalled();
  });
});

describe("Now playing", () => {
  it("is told once when a Track starts to play", () => {
    const tell = vi.fn(async () => {});
    let listener = (_: unknown) => {};
    const player = { usePlayer: { subscribe: (f: (s: unknown) => void) => void (listener = f) } };
    connectScrobble(player as never, tell);
    const state = { queue: { items: [track], order: [0], position: 0 }, status: "loading" };
    listener(state);
    listener({ ...state, status: "playing" });
    listener({ ...state, status: "playing" });
    expect(tell.mock.calls).toEqual([[track]]);
  });
});

describe("Discord status", () => {
  it("follows play, pause and seek, and stays quiet between them", async () => {
    const send = vi.fn(async (_: unknown) => {});
    const player = createPlayer(fake({}), async () => ({ url: "u", mimeType: "" }));
    let now = 100_000;
    connectDiscord(player, () => true, send, () => now);
    player.usePlayer.setState({ queue: { ...player.usePlayer.getState().queue, items: [track], order: [0], position: 0 }, status: "playing" });
    player.useProgress.setState({ positionSec: 1 });
    now += 1000;
    player.useProgress.setState({ positionSec: 2 });
    player.useProgress.setState({ positionSec: 60 });
    player.usePlayer.setState({ status: "paused" });
    expect(send.mock.calls.map(([a]) => a && (a as { startedAt: number }).startedAt)).toEqual([100_000, 41_000, null]);
  });

  it("says which album and cover the Track has", () => {
    const send = vi.fn(async (_: unknown) => {});
    const player = createPlayer(fake({}), async () => ({ url: "u", mimeType: "" }));
    connectDiscord(player, () => true, send, () => 0);
    const item = { ...track, album: { title: "First" }, thumbnailUrl: "https://c/1" };
    player.usePlayer.setState({ queue: { ...player.usePlayer.getState().queue, items: [item], order: [0], position: 0 }, status: "playing" });
    expect(send).toHaveBeenCalledWith(expect.objectContaining({ videoId: "a", album: "First", coverUrl: "https://c/1" }));
  });

  it("offers the Jam only to host, and only when that is turned on", () => {
    const send = vi.fn(async (_: unknown) => {});
    const player = createPlayer(fake({}), async () => ({ url: "u", mimeType: "" }));
    connectDiscord(player, () => true, send, () => 0);
    const jam = () => (send.mock.calls.at(-1)?.[0] as { jam?: unknown }).jam;
    player.usePlayer.setState({ queue: { ...player.usePlayer.getState().queue, items: [track], order: [0], position: 0 }, status: "playing" });
    useJam.setState({ ...OUT, role: "host", invite: { code: "KJ1-x", link: "" } });
    expect(jam()).toBeUndefined();
    useSettings.setState({ discordJam: true });
    expect(jam()).toEqual({ code: "KJ1-x", people: 1 });
    useJam.setState({ guests: ["An"] });
    expect(jam()).toEqual({ code: "KJ1-x", people: 2 });
    useJam.setState({ role: "guest", invite: null });
    expect(jam()).toBeUndefined();
    useJam.setState({ ...OUT });
    useSettings.setState({ discordJam: false });
  });
});
