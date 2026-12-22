import { describe, expect, it, vi } from "vitest";
import type { Track } from "../lib/api";
import { connectSponsorBlock } from "./sponsor";
import { NativeAudioEngine, type EngineReport } from "./native";
import { createPlayer } from "./store";
import { connectSystemControls } from "./systemControls";

const invoke = vi.hoisted(() => vi.fn(async (_command: string, _args?: unknown) => {}));
vi.mock("@tauri-apps/api/core", () => ({ invoke, isTauri: () => false }));

const flush = () => new Promise((r) => setTimeout(r, 0));
const track: Track = { videoId: "a", title: "Song", artists: ["One", "Two"], durationSec: 100 };

async function setup() {
  let session = 0;
  let report: (r: Partial<EngineReport> & { type: EngineReport["type"] }) => void = () => {};
  const engine = new NativeAudioEngine(async (handler) => {
    report = (r) => handler({ session, position: 0, duration: 100, ...r });
  });
  const player = createPlayer(engine, async () => ({ url: "u", mimeType: "audio/webm" }));
  const start = async () => {
    player.usePlayer.getState().playQueue([track]);
    await flush();
    const loads = invoke.mock.calls.filter(([c]) => c === "engine_load");
    session = (loads[loads.length - 1][1] as { session: number }).session;
  };
  return { player, start, report: (r: Parameters<typeof report>[0]) => report(r) };
}

describe("system media controls with the native engine", () => {
  it("show the Track, update every few seconds and leave when WebView2 takes over", async () => {
    const t = await setup();
    let native = true;
    const send = vi.fn(async () => {});
    connectSystemControls(t.player, () => native, send);
    await t.start();
    t.report({ type: "playing" });
    await flush();
    expect(send).toHaveBeenLastCalledWith(
      expect.objectContaining({ title: "Song", artists: "One, Two", playing: true }),
    );
    const before = send.mock.calls.length;
    t.report({ type: "timeupdate", position: 1 });
    t.report({ type: "timeupdate", position: 4 });
    await flush();
    expect(send.mock.calls.length).toBe(before);
    t.report({ type: "timeupdate", position: 6 });
    await flush();
    expect(send).toHaveBeenLastCalledWith(expect.objectContaining({ position: 6, duration: 100 }));
    native = false;
    t.player.usePlayer.getState().toggle();
    await flush();
    expect(send).toHaveBeenLastCalledWith(null);
  });

  it("lets SponsorBlock skip a segment", async () => {
    const t = await setup();
    connectSponsorBlock(
      t.player,
      () => true,
      async () => [{ start: 10, end: 20 }],
    );
    await t.start();
    t.report({ type: "playing" });
    invoke.mockClear();
    t.report({ type: "timeupdate", position: 11 });
    await flush();
    expect(invoke).toHaveBeenCalledWith("engine_seek", expect.objectContaining({ seconds: 20 }));
  });
});
