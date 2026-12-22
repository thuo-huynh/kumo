import { describe, expect, it, vi } from "vitest";
import type { AudioEngine } from "./engine";
import { connectMediaSession, connectNotifications } from "./media";
import { createPlayer } from "./store";

const tracks = ["a", "b"].map((id) => ({ videoId: id, title: id, artists: ["A", "B"], durationSec: 100 }));
const flush = () => new Promise((r) => setTimeout(r, 0));

describe("media session", () => {
  it("shows the Track and drives the Player", async () => {
    vi.stubGlobal(
      "MediaMetadata",
      class {
        constructor(init: object) {
          Object.assign(this, init);
        }
      },
    );
    const handlers: Record<string, (details: object) => void> = {};
    const session = {
      metadata: null as { title: string; artist: string } | null,
      playbackState: "none",
      setActionHandler: (action: string, handler: (details: object) => void) => (handlers[action] = handler),
      setPositionState: vi.fn(),
    };
    const engine = new Proxy(
      { play: async () => {}, getPosition: () => 0, getDuration: () => 100 } as Record<string, unknown>,
      { get: (target, key) => target[key as string] ?? (() => {}) },
    ) as unknown as AudioEngine;
    const player = createPlayer(engine, async () => ({ url: "u", mimeType: "audio/webm" }));
    connectMediaSession(player, session as unknown as MediaSession);
    const notify = vi.fn(async (_title: string, _artists: string) => {});
    let wanted = true;
    connectNotifications(player, () => wanted, notify);

    player.usePlayer.getState().playQueue(tracks);
    await flush();
    expect(session.metadata).toMatchObject({ title: "a", artist: "A, B" });
    expect(session.playbackState).toBe("playing");
    handlers.pause({});
    handlers.pause({});
    expect(session.playbackState).toBe("paused");
    handlers.play({});
    expect(session.playbackState).toBe("playing");
    handlers.nexttrack({});
    expect(session.metadata?.title).toBe("b");
    await flush();
    expect(notify.mock.calls.map((c) => c[0])).toEqual(["a", "b"]);
    wanted = false;
    handlers.previoustrack({});
    expect(session.metadata?.title).toBe("a");
    expect(notify).toHaveBeenCalledTimes(2);
    vi.unstubAllGlobals();
  });
});
