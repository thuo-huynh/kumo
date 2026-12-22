import { describe, expect, it, vi } from "vitest";
import type { Track } from "../lib/api";
import { useCast } from "./cast";
import type { AudioEngine, EngineEvent } from "./engine";
import { connectTray } from "./media";
import { useRemoteOutput } from "./remote";
import { createPlayer } from "./store";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn(async () => {}), isTauri: () => false }));

const flush = () => new Promise((r) => setTimeout(r, 0));
const tracks: Track[] = [{ videoId: "a", title: "a", artists: [], durationSec: 100 }];

async function playing() {
  const handlers = new Map<EngineEvent, () => void>();
  const engine: AudioEngine = {
    load: () => {},
    play: async () => {},
    pause: () => {},
    seek: () => {},
    setVolume: () => {},
    setMuted: () => {},
    getPosition: () => 0,
    getDuration: () => 100,
    getError: () => "",
    on: (event, handler) => void handlers.set(event, handler),
  };
  const player = createPlayer(engine, async () => ({ url: "u", mimeType: "audio/webm" }));
  let action: (payload: string) => void = () => {};
  connectTray(player, async (event, handler) => {
    if (event === "player-action") action = (payload) => handler({ payload } as never);
    return () => {};
  });
  player.usePlayer.getState().playQueue(tracks, 0);
  await flush();
  handlers.get("playing")!();
  return { action, status: () => player.usePlayer.getState().status };
}

describe("the computer's output is unplugged", () => {
  it("pauses what is playing here", async () => {
    useRemoteOutput.setState({ name: null });
    const { action, status } = await playing();
    action("unplugged");
    expect(status()).toBe("paused");
  });

  it("leaves playback on a paired phone alone, though a pause key still works", async () => {
    useRemoteOutput.setState({ name: "Phone" });
    const { action, status } = await playing();
    action("unplugged");
    expect(status()).toBe("playing");
    action("pause");
    expect(status()).toBe("paused");
    useRemoteOutput.setState({ name: null });
  });

  it("leaves playback on a cast device alone", async () => {
    useCast.setState({ name: "Speaker" });
    const { action, status } = await playing();
    action("unplugged");
    expect(status()).toBe("playing");
    useCast.setState({ name: null });
  });
});
