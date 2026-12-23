import { beforeEach, describe, expect, it, vi } from "vitest";
import type { Track } from "../lib/api";
import { NativeAudioEngine, type EngineReport } from "./native";
import { createPlayer } from "./store";
import { onSpectrum } from "./spectrum";
import { useUi } from "../stores/ui";
import { SwitchableEngine } from "./switch";

const invoke = vi.hoisted(() => vi.fn(async (_command: string, _args?: unknown) => {}));
vi.mock("@tauri-apps/api/core", () => ({ invoke, isTauri: () => false }));

const flush = () => new Promise((r) => setTimeout(r, 0));
const tracks: Track[] = ["a", "b"].map((id) => ({ videoId: id, title: id, artists: [], durationSec: 100 }));
const sent = () => invoke.mock.calls.map(([command, args]) => [command, args]);

/** A WebView engine that only remembers what it was told. */
const webview = () => {
  const told = { url: "", playing: false, position: 0 };
  return {
    told,
    load: (url: string) => void (told.url = url),
    play: async () => void (told.playing = true),
    pause: () => void (told.playing = false),
    release: () => void (told.url = ""),
    seek: (sec: number) => void (told.position = sec),
    setVolume: () => {},
    setMuted: () => {},
    getPosition: () => told.position,
    getDuration: () => 100,
    getError: () => "",
    on: () => {},
  };
};

describe("the native engine behind the Player", () => {
  let report: (r: Partial<EngineReport> & { type: EngineReport["type"] }) => void;
  let session = 0;
  const html = webview();
  let engine: SwitchableEngine;
  let player: ReturnType<typeof createPlayer>;
  const state = () => player.usePlayer.getState();

  beforeEach(async () => {
    invoke.mockClear();
    engine = new SwitchableEngine({
      webview: () => html,
      native: () =>
        new NativeAudioEngine(async (handler) => {
          report = (r) => handler({ session, position: 0, duration: 100, ...r });
        }),
    });
    engine.select("native");
    player = createPlayer(engine, async (id) => ({ url: `u:${id}`, mimeType: "audio/webm" }));
    state().playQueue(tracks, 0);
    await flush();
    session = (invoke.mock.calls.find(([c]) => c === "engine_load")![1] as { session: number }).session;
  });

  it("loads, plays, follows reports and moves on at the end", async () => {
    expect(sent()).toContainEqual(["engine_load", { url: "u:a", session }]);
    expect(sent().at(-1)?.[0]).toBe("engine_play");
    report({ type: "playing" });
    expect(state().status).toBe("playing");
    report({ type: "timeupdate", position: 12 });
    expect(player.useProgress.getState()).toEqual({ positionSec: 12, durationSec: 100 });
    report({ type: "waiting", position: 12 });
    expect(state().status).toBe("loading");
    report({ type: "ended", position: 100 });
    await flush();
    expect(sent()).toContainEqual(["engine_load", { url: "u:b", session: session + 1 }]);
  });

  it("ignores reports from before a seek", async () => {
    state().seek(50);
    await flush();
    expect(sent().at(-1)).toEqual(["engine_seek", { seconds: 50, session: session + 1 }]);
    report({ type: "timeupdate", position: 3 });
    expect(player.useProgress.getState().positionSec).toBe(50);
  });

  it("keeps the error's kind", () => {
    report({ type: "error", message: "offline", code: "network" });
    expect(state()).toMatchObject({ status: "error", error: { code: "network", message: "offline" } });
  });

  it("passes the spectrum on without moving the Player", () => {
    const seen: number[][] = [];
    const stop = onSpectrum((bands) => seen.push(bands));
    report({ type: "playing" });
    report({ type: "timeupdate", position: 12 });
    report({ type: "spectrum", bands: [0.5] });
    stop();
    expect(seen).toEqual([[0.5]]);
    expect(player.useProgress.getState().positionSec).toBe(12);
  });

  it("says when exclusive mode was refused, and carries on", () => {
    report({ type: "playing" });
    report({ type: "exclusiverefused" });
    expect(state().status).toBe("playing");
    expect(useUi.getState().toasts.at(-1)?.tone).toBe("error");
  });

  it("hands the stream and position over when Settings change the engine", async () => {
    report({ type: "playing" });
    report({ type: "timeupdate", position: 30 });
    engine.select("webview");
    await flush();
    expect(html.told).toEqual({ url: "u:a", playing: true, position: 30 });
    expect(sent().at(-1)?.[0]).toBe("engine_pause");
    // The one switched away from no longer moves the Player, and lets go.
    report({ type: "ended" });
    expect(state().queue.position).toBe(0);
    engine.select("native");
    expect(html.told.url).toBe("");
  });

  it("leaves a station to the WebView, whatever was chosen", async () => {
    engine.load("http://a.example/mp3#live");
    void engine.play();
    expect(html.told).toMatchObject({ url: "http://a.example/mp3#live", playing: true });
    engine.select("webview");
    engine.select("native");
    expect(html.told.url).toBe("http://a.example/mp3#live");
    engine.load("u:b");
    expect(html.told).toMatchObject({ url: "", playing: false });
  });
});
