/** What moves and what takes its colour from a cover: the edge light, the seek bar, the top of Home. */
import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { act, cleanup, fireEvent, render, screen, within } from "@testing-library/react";
import { createMemoryRouter, RouterProvider } from "react-router";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { Providers, routes } from "./App";
import { legs } from "./components/EdgeLight";
import { partOfDay } from "./components/HomeTop";
import { DEFAULT_SETTINGS, type AlbumSummary, type Playlist, type Track } from "./lib/api";
import { colourless, contrast, lively } from "./lib/color";
import { calm, vivid } from "./lib/coverField";
import { Drift } from "./lib/drift";
import { beatOf, startOn, strays } from "./lib/frames";
import { blobsAt } from "./lib/glow";
import { pour } from "./lib/lava";
import i18n from "./lib/i18n";
import { playNow } from "./lib/queue";
import { secondaryText } from "./lib/theme";
import { PRESETS } from "./lib/themes";
import { shortcutsOf } from "./lib/useHome";
import { usePlayer, useProgress } from "./player/store";
import { loadSettings, useSettings } from "./stores/settings";
import { useUi } from "./stores/ui";

const invoke = vi.hoisted(() => vi.fn());
vi.mock("@tauri-apps/api/core", () => ({ invoke, isTauri: () => false, convertFileSrc: (p: string) => p }));
vi.mock("@tauri-apps/api/event", () => ({ listen: async () => () => {} }));

const track = (id: string): Track => ({ videoId: id, title: `Song ${id}`, artists: ["Artist"], durationSec: 200 });
const list = (id: string, isLiked = false, trackCount = 2): Playlist => ({ id, name: `List ${id}`, isLiked, trackCount });
const album = (id: string): AlbumSummary => ({ browseId: `MPRE${id}`, title: `Album ${id}`, artists: ["Artist"], kind: "album" });

let replies: Record<string, unknown>;

beforeEach(async () => {
  replies = {
    catalog_home: [],
    library_liked_list: [],
    library_playlists_list: [list("1"), list("liked", true)],
    library_playlist_get: { playlist: list("1"), tracks: [track("x"), track("y")] },
    library_saved_albums_list: [album("1")],
    library_followed_artists_list: [],
    stream_resolve: { url: "u", mimeType: "audio/webm" },
  };
  invoke.mockReset().mockImplementation(async (command: string) => replies[command] ?? null);
  usePlayer.setState({ queue: playNow([track("a")]), status: "playing", error: null, stream: null });
  useUi.setState({ nowPlaying: false, mini: null });
  useProgress.setState({ positionSec: 100, durationSec: 200 });
  useSettings.setState({ ...DEFAULT_SETTINGS, language: "en", welcomed: true });
  await i18n.changeLanguage("en");
});
afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
});

function open(path = "/") {
  const client = new QueryClient({ defaultOptions: { queries: { retry: false } } });
  render(
    <QueryClientProvider client={client}>
      <Providers>
        <RouterProvider router={createMemoryRouter(routes, { initialEntries: [path] })} />
      </Providers>
    </QueryClientProvider>,
  );
}

describe("the light around the window", () => {
  it("shines only while music plays, and can be turned off", async () => {
    open("/settings/appearance");
    expect(await screen.findByTestId("edge-light")).toHaveAttribute("data-playing", "true");
    act(() => usePlayer.setState({ status: "paused" }));
    expect(screen.getByTestId("edge-light")).toHaveAttribute("data-playing", "false");
    act(() => useSettings.setState({ edgeLightOff: true }));
    expect(screen.queryByTestId("edge-light")).toBeNull();
  });

  it("enters each side as its head turns the corner, and has left the last one after a lap", () => {
    const { beam, sides } = legs(1000, 600);
    expect(beam).toBeCloseTo(384);
    expect(sides.map((s) => s.begins * 3200)).toEqual([0, 1000, 1600, 2600]);
    // It goes on along one side for its own length after the head has left it.
    for (const { to, share } of sides) expect(share * 3200).toBeCloseTo(to);
    expect(legs(300, 200).beam).toBe(160);
  });
});

describe("the glow behind the window", () => {
  const glow = () => screen.queryByTestId("glow");

  it("moves only while music plays, apart from the edge light", async () => {
    open("/settings/appearance");
    expect(await screen.findByTestId("glow")).toHaveAttribute("data-moving", "true");
    expect(glow()!.children).toHaveLength(7);
    act(() => usePlayer.setState({ status: "paused" }));
    expect(glow()).toHaveAttribute("data-moving", "false");
    expect(glow()!.children).toHaveLength(7);
    act(() => useSettings.setState({ edgeLightOff: true }));
    expect(glow()).toBeInTheDocument();
    act(() => useSettings.setState({ edgeLightOff: false, glowMotion: "still" }));
    expect(glow()).toBeNull();
    expect(screen.getByTestId("edge-light")).toBeInTheDocument();
  });

  it("stands while Now Playing or the Mini player covers it, or nobody sees it", async () => {
    open("/settings/appearance");
    await screen.findByTestId("glow");
    for (const covering of [{ nowPlaying: true }, { mini: "strip" as const }]) {
      act(() => useUi.setState(covering));
      expect(glow()).toHaveAttribute("data-moving", "false");
      act(() => useUi.setState({ nowPlaying: false, mini: null }));
      expect(glow()).toHaveAttribute("data-moving", "true");
    }
    const hidden = vi.spyOn(document, "hidden", "get").mockReturnValue(true);
    act(() => void document.dispatchEvent(new Event("visibilitychange")));
    expect(glow()).toHaveAttribute("data-moving", "false");
    hidden.mockRestore();
  });

  it("stands when Windows asks for less motion", async () => {
    const media = window.matchMedia;
    vi.spyOn(window, "matchMedia").mockImplementation((query) => ({ ...media(query), matches: query.includes("reduce") || query.includes("dark") }));
    open("/settings/appearance");
    expect(await screen.findByTestId("glow")).toHaveAttribute("data-moving", "false");
    expect(glow()!.children).toHaveLength(7);
  });

  it("is chosen in Settings and kept, and locked while the glow is off", async () => {
    open("/settings/appearance");
    const choice = within(await screen.findByRole("radiogroup", { name: "Background glow motion" }));
    expect(choice.getByRole("radio", { name: "Soft clouds" })).toBeChecked();
    fireEvent.click(choice.getByRole("radio", { name: "Still" }));
    expect(glow()).toBeNull();
    await vi.waitFor(() => expect(invoke.mock.calls.at(-1)).toMatchObject(["settings_set", { settings: { glowMotion: "still", glow: "medium" } }]));
    fireEvent.click(choice.getByRole("radio", { name: "Soft clouds" }));
    fireEvent.click(within(screen.getByRole("radiogroup", { name: "Background glow" })).getByRole("radio", { name: "Off" }));
    expect(glow()).toBeNull();
    expect(choice.getByRole("radio", { name: "Soft clouds" })).toBeDisabled();
  });

  it("changes to lava drops at once, without touching the music", async () => {
    open("/settings/appearance");
    const choice = within(await screen.findByRole("radiogroup", { name: "Background glow motion" }));
    expect(choice.getAllByRole("radio").map((x) => x.textContent)).toEqual(["Soft clouds", "Lava drops", "Still"]);
    fireEvent.click(choice.getByRole("radio", { name: "Lava drops" }));
    expect(glow()).toHaveAttribute("data-style", "lava");
    expect(glow()).toHaveAttribute("data-moving", "true");
    expect(glow()!.querySelectorAll("canvas")).toHaveLength(1);
    expect(glow()!.children).toHaveLength(1);
    expect(usePlayer.getState().status).toBe("playing");
    await vi.waitFor(() => expect(invoke.mock.calls.at(-1)).toMatchObject(["settings_set", { settings: { glowMotion: "lava" } }]));
    act(() => usePlayer.setState({ status: "paused" }));
    expect(glow()).toHaveAttribute("data-moving", "false");
  });

  it("joins drops that come near, and is nowhere stronger than the glow chosen", () => {
    const drop = (x: number, second = false) => ({ x, y: 50, size: 1, swell: 1, second });
    const poured = (blobs: ReturnType<typeof drop>[]) => {
      const out = new Uint8ClampedArray(100 * 100 * 4);
      pour(out, 100, 100, blobs, { colors: [[200, 0, 0], [0, 0, 200]], share: 0.5 });
      return (x: number) => [...out.slice((50 * 100 + x) * 4, (50 * 100 + x) * 4 + 4)];
    };
    const near = poured([drop(35), drop(65, true)]);
    const apart = poured([drop(10), drop(90, true)]);
    expect(near(50)[3]).toBeGreaterThan(100);
    expect(apart(50)[3]).toBeLessThan(50);
    // Half of each colour where they meet.
    expect(near(50).slice(0, 3)).toEqual([100, 0, 100]);
    const heap = poured(Array.from({ length: 7 }, () => drop(50)));
    for (let x = 0; x < 100; x++) expect(heap(x)[3]).toBeLessThanOrEqual(128);
  });

  it("takes as long for a lap as Settings say, and goes on from where it was", async () => {
    vi.useFakeTimers({ toFake: ["requestAnimationFrame", "cancelAnimationFrame", "performance"] });
    const seen: number[] = [];
    let lap = 90_000;
    const drift = new Drift(() => lap);
    drift.use({ show: (u) => void seen.push(u), remove() {} });
    drift.set(true, false);
    vi.advanceTimersByTime(10_000);
    const before = seen.at(-1)!;
    lap = 30_000;
    drift.again();
    expect(seen.at(-1)).toBe(before);
    vi.advanceTimersByTime(3000);
    expect(seen.at(-1)! - before).toBeCloseTo(0.1, 2);
    vi.useRealTimers();
  });

  it("has its lap set in Settings, from 30 to 180 seconds, while it moves", async () => {
    replies.settings_get = { language: "en", welcomed: true, glowLapSec: 0 };
    await loadSettings();
    open("/settings/appearance");
    const slider = await screen.findByRole("slider", { name: "Time for one lap of the glow" });
    expect(slider).toHaveAttribute("aria-valuetext", "90 s");
    fireEvent.keyDown(slider, { key: "ArrowRight" });
    await vi.waitFor(() => expect(invoke.mock.calls.at(-1)).toMatchObject(["settings_set", { settings: { glowLapSec: 100 } }]));
    fireEvent.keyDown(slider, { key: "Home" });
    expect(slider).toHaveAttribute("aria-valuetext", "30 s");
    fireEvent.keyDown(slider, { key: "End" });
    expect(slider).toHaveAttribute("aria-valuetext", "180 s");
    expect(glow()!.children).toHaveLength(7);
    act(() => useSettings.setState({ glowMotion: "still" }));
    expect(slider).toHaveAttribute("data-disabled");
  });

  it("is soft clouds for Settings from before there was a choice", async () => {
    replies.settings_get = { language: "en", welcomed: true, glow: "strong", edgeLightOff: true };
    await loadSettings();
    expect(useSettings.getState()).toMatchObject({ glowMotion: "clouds", glow: "strong", edgeLightOff: true });
  });

  it("closes its lap without a jump, near the edges of the window", () => {
    const [start, end] = [blobsAt(0, 1200, 800), blobsAt(1, 1200, 800)];
    start.forEach((blob, i) => {
      for (const key of ["x", "y", "swell"] as const) expect(end[i][key]).toBeCloseTo(blob[key], 6);
    });
    for (let u = 0; u < 1; u += 0.01)
      for (const { x, y } of blobsAt(u, 1200, 800)) {
        expect(x).toBeGreaterThanOrEqual(0);
        expect(x).toBeLessThanOrEqual(1200);
        // Seen from the middle, never much nearer than four fifths of the way out.
        expect(Math.max(Math.abs(x / 600 - 1), Math.abs(y / 400 - 1))).toBeGreaterThan(0.5);
      }
  });

  it("eases to a stand in about 1.6 s, asks for no frames then, and goes on from there", () => {
    vi.useFakeTimers({ toFake: ["requestAnimationFrame", "cancelAnimationFrame", "performance"] });
    const seen: number[] = [];
    const drift = new Drift(() => 90_000);
    drift.use({ show: (u) => void seen.push(u), remove() {} });
    drift.set(true, false);
    vi.advanceTimersByTime(10_000);
    const turning = seen.at(-1)!;
    // Ten seconds of a lap of ninety, less what getting up to speed took.
    expect(turning).toBeCloseTo((10 - 0.8) / 90, 3);
    drift.set(false, false);
    vi.advanceTimersByTime(1700);
    const stood = seen.at(-1)!;
    expect(stood - turning).toBeCloseTo(0.8 / 90, 3);
    expect(vi.getTimerCount()).toBe(0);
    drift.set(true, false);
    vi.advanceTimersByTime(20);
    expect(seen.at(-1)! - stood).toBeLessThan(0.001);
    drift.set(true, true);
    expect(vi.getTimerCount()).toBe(0);
    vi.useRealTimers();
  });
});

describe("the beat of what moves", () => {
  const frames = (hz: number) => Array.from({ length: 61 }, (_, i) => 500 + (i * 1000) / hz + (i % 2 ? 0.1 : -0.1));

  it("is about 60 a second, and every so many frames of the screen", () => {
    const every = [60, 75, 120, 130, 144, 165, 240].map((hz) => beatOf(frames(hz)).every);
    expect(every).toEqual([1, 1, 2, 2, 2, 3, 4]);
    for (const hz of [120, 130, 144, 165, 240]) {
      const { step, every } = beatOf(frames(hz));
      expect(step).toBeCloseTo((every * 1000) / hz, 1);
      expect(1000 / step).toBeGreaterThan(54);
      expect(1000 / step).toBeLessThan(73);
    }
  });

  it("does not take a missed frame for a slow screen", () => {
    const times = frames(165).map((time, i) => time + (i > 30 ? 20 : 0));
    expect(beatOf(times).step).toBeCloseTo(3000 / 165, 1);
  });

  it("is kept while it fits, and left when the frame rate changes or it creeps", () => {
    const old = beatOf(frames(130));
    expect(strays(old, beatOf(frames(130)))).toBe(false);
    expect(strays(old, beatOf(frames(166)))).toBe(true);
    // The same frames some time later, heard a little off.
    const later = (ms: number) => beatOf(frames(130).map((time) => time + (13 * 2000) / 130 + ms));
    expect(strays(old, later(1))).toBe(false);
    expect(strays(old, later(3))).toBe(true);
    expect(strays(beatOf(frames(60)), beatOf(frames(60).map((time) => time + 5)))).toBe(false);
  });

  it("changes between two frames, for everything at once", () => {
    const beat = beatOf(frames(165));
    // The phases of laps of any length, wherever they are.
    for (const done of [0, 3, 1234.5, 20_000]) {
      const start = startOn(beat, 9000, done);
      expect(start).toBeLessThanOrEqual(9000 - done);
      expect(9000 - done - start).toBeLessThan(beat.step);
      const beats = (start - beat.phase) / beat.step;
      expect(beats).toBeCloseTo(Math.round(beats), 6);
    }
    const frame = beat.step / beat.every;
    expect((frames(165)[60] - beat.phase) / frame).toBeCloseTo(0.5, 6);
  });
});

describe("the size of the interface", () => {
  it("follows the handle in words, and changes only once it is let go", async () => {
    open("/settings/appearance");
    const slider = await screen.findByRole("slider", { name: i18n.t("settings.scale") });
    const root = slider.parentElement!.parentElement!;
    for (const name of ["setPointerCapture", "releasePointerCapture"] as const) vi.spyOn(HTMLElement.prototype, name).mockImplementation(() => {});
    vi.spyOn(HTMLElement.prototype, "hasPointerCapture").mockReturnValue(true);
    root.getBoundingClientRect = () => new DOMRect(0, 0, 700, 18);
    fireEvent.pointerDown(slider, { clientX: 200, button: 0 });
    fireEvent.pointerMove(slider, { clientX: 500 });
    expect(slider).toHaveAttribute("aria-valuenow", "130");
    expect(useSettings.getState().uiScale).toBe(100);
    fireEvent.pointerUp(slider, { clientX: 500 });
    await vi.waitFor(() => expect(useSettings.getState().uiScale).toBe(130));
  });
});

describe("the seek bar", () => {
  const wave = async () => within(await screen.findByRole("contentinfo")).queryByTestId("wave");

  it("lies flat while nothing plays, and keeps its wave when that is chosen", async () => {
    open();
    expect(await wave()).toHaveAttribute("data-flat", "false");
    act(() => usePlayer.setState({ status: "paused" }));
    expect(await wave()).toHaveAttribute("data-flat", "true");
    act(() => useSettings.setState({ seekStyle: "still" }));
    expect(await wave()).toHaveAttribute("data-flat", "false");
    act(() => useSettings.setState({ seekStyle: "line" }));
    expect(await wave()).toBeNull();
  });
});

describe("the top of Home", () => {
  it("greets, shows what is playing and opens or plays what is in the Library", async () => {
    open();
    expect(await screen.findByRole("heading", { level: 1, name: /what should we play/ })).toBeInTheDocument();
    expect(within(screen.getByRole("region", { name: "Now playing" })).getByText("Song a")).toBeInTheDocument();
    const quick = await screen.findByRole("region", { name: "Quick access to your Library" });
    expect((await within(quick).findAllByRole("link")).map((a) => a.getAttribute("href"))).toEqual(["/liked", "/library/playlist/1", "/album/MPRE1"]);
    fireEvent.click(within(quick).getByRole("button", { name: "Play List 1" }));
    await vi.waitFor(() => expect(usePlayer.getState().queue.items.map((i) => i.videoId)).toEqual(["x", "y"]));
  });

  it("plays an Album from its card without opening it", async () => {
    replies.catalog_home = [{ title: "New", items: [{ type: "album", ...album("9") }] }];
    replies.catalog_album = { album: album("9"), tracks: [track("n")] };
    open();
    fireEvent.click(await screen.findByRole("button", { name: "Play Album 9" }));
    await vi.waitFor(() => expect(usePlayer.getState().queue.items.map((i) => i.videoId)).toEqual(["n"]));
    expect(screen.getByRole("link", { name: /Album 9/ })).toHaveAttribute("href", "/album/MPRE9");
  });

  it("names the hours as the Daylist does", () => {
    expect([4, 5, 11, 12, 16, 17, 21, 22].map(partOfDay)).toEqual(["night", "morning", "morning", "afternoon", "afternoon", "evening", "evening", "night"]);
  });

  it("leaves room for albums among many playlists, and leaves empty playlists out", () => {
    const many = Array.from({ length: 12 }, (_, i) => list(String(i)));
    const names = (items: ReturnType<typeof shortcutsOf>) => items.map((i) => (i.type === "library" ? i.id : i.browseId));
    expect(names(shortcutsOf([...many, list("liked", true)], ["a", "b"].map(album)))).toEqual(["liked", "0", "1", "2", "3", "4", "MPREa", "MPREb"]);
    expect(names(shortcutsOf([list("liked", true, 0)], []))).toEqual([]);
  });
});

describe("colours from a cover", () => {
  it("leave the Theme its Accent when the cover is black and white", async () => {
    const accent = () => document.documentElement.style.getPropertyValue("--k-accent-line").toLowerCase();
    let base = "#a6a4a2";
    const before = invoke.getMockImplementation()!;
    invoke.mockImplementation(async (command: string, args: unknown) => (command === "accent_from_cover" ? { base } : before(command, args)));
    const cover = (id: string) => ({ ...track(id), thumbnailUrl: `https://i.ytimg.com/${id}.jpg` });
    // No glow, which would make the Accent paler to read on.
    useSettings.setState({ accentMode: "album", glow: "off" });
    usePlayer.setState({ queue: playNow([cover("grey")]) });
    open();
    await vi.waitFor(() => expect(accent()).toBe("#ddff47"));
    base = "#e6abaa";
    act(() => usePlayer.setState({ queue: playNow([cover("pink")]) }));
    await vi.waitFor(() => expect(accent()).toBe("#f79b99"));
  });

  it("stay under text that reads on them, in every Theme", () => {
    for (const theme of Object.values(PRESETS))
      for (const color of ["#ffffff", "#000000", "#f6aac4", "#0c6f6e", "#ff0000"]) {
        const under = calm(color, theme, "medium");
        for (const text of [theme.keys.text, secondaryText(theme, "medium")]) expect(contrast(text, under)).toBeGreaterThanOrEqual(4.5);
      }
  });

  it("are led by the strong ones, and a grey cover gives none", () => {
    const pixels = Array.from({ length: 32 * 32 }, (_, i) => (i % 8 === 0 ? [255, 0, 0, 255] : [128, 128, 128, 255])).flat();
    const [red, green] = vivid(pixels, 0, 0);
    expect(red - green).toBeGreaterThan(180);
    expect(colourless("#c6c6c6")).toBe(true);
    expect(colourless("#8f3b2a")).toBe(false);
    // The pale pink of a real cover, and what it becomes.
    expect(lively("#e6abaa")).toBe("#f79b99");
    expect(lively("#ddff47")).toBe("#ddff47");
  });
});
