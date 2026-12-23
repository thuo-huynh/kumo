import { describe, expect, it, vi } from "vitest";
import type { AudioEngine } from "./engine";
import { createPreview } from "./preview";
import { connectScrobble } from "./scrobble";
import { connectSponsorBlock } from "./sponsor";
import { createPlayer } from "./store";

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
