import { describe, expect, it, vi } from "vitest";
import type { AudioEngine } from "./engine";
import { connectNotifications } from "./media";
import { createPlayer } from "./store";

const tracks = ["a", "b"].map((id) => ({ videoId: id, title: id, artists: ["A", "B"], durationSec: 100 }));
const flush = () => new Promise((r) => setTimeout(r, 0));

describe("track notifications", () => {
  it("announces each Track once, while wanted", async () => {
    const engine = new Proxy(
      { play: async () => {}, getPosition: () => 0, getDuration: () => 100 } as Record<string, unknown>,
      { get: (target, key) => target[key as string] ?? (() => {}) },
    ) as unknown as AudioEngine;
    const player = createPlayer(engine, async () => ({ url: "u", mimeType: "audio/webm" }));
    const notify = vi.fn(async (_title: string, _artists: string) => {});
    let wanted = true;
    connectNotifications(player, () => wanted, notify);

    player.usePlayer.getState().playQueue(tracks);
    await flush();
    player.usePlayer.getState().toggle();
    player.usePlayer.getState().toggle();
    player.usePlayer.getState().next();
    await flush();
    expect(notify.mock.calls.map((c) => c[0])).toEqual(["a", "b"]);
    wanted = false;
    player.usePlayer.getState().previous();
    await flush();
    expect(notify).toHaveBeenCalledTimes(2);
  });
});
