import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { createMemoryRouter, RouterProvider } from "react-router";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { Providers, routes } from "./App";
import { DEFAULT_SETTINGS, type Track } from "./lib/api";
import i18n from "./lib/i18n";
import { emptyQueue } from "./lib/queue";
import { singleQueue, usePlayer, useProgress } from "./player/store";
import { useSettings } from "./stores/settings";
import { useUi } from "./stores/ui";

const invoke = vi.hoisted(() => vi.fn());
vi.mock("@tauri-apps/api/core", () => ({ invoke, isTauri: () => false, convertFileSrc: (p: string) => p }));

const track = (id: string): Track => ({
  videoId: id,
  title: `Song ${id}`,
  artists: ["Artist"],
  artistId: "UC1",
  durationSec: 185,
});
const album = { browseId: "MPRE1", title: "Record", artists: ["Artist"], kind: "album" as const };

let replies: Record<string, unknown>;

beforeEach(async () => {
  replies = {
    library_liked_list: [],
    library_playlists_list: [],
    history_private_get: false,
    stream_resolve: { url: "u", mimeType: "audio/webm" },
    catalog_album: { album, tracks: [track("a"), track("b")] },
    catalog_artist: { artist: { channelId: "UC1", name: "Artist" }, topSongs: [], albums: [], singles: [] },
    radio_for: [track("x"), track("y")],
  };
  invoke.mockReset().mockImplementation(async (command: string, args?: Record<string, unknown>) => {
    const value = replies[command] ?? null;
    if ((value as { code?: string } | null)?.code) throw value;
    return typeof value === "function" ? value(args) : value;
  });
  usePlayer.setState({ ...singleQueue(), queue: emptyQueue(), status: "idle", error: null });
  useProgress.setState({ positionSec: 0, durationSec: 0 });
  useUi.setState({ toasts: [], nowPlaying: false, palette: false, mini: null, queueOpen: false });
  useSettings.setState({ ...DEFAULT_SETTINGS, language: "en", welcomed: true });
  await i18n.changeLanguage("en");
});

afterEach(cleanup);

function open(path: string) {
  const router = createMemoryRouter(routes, { initialEntries: [path] });
  const client = new QueryClient({ defaultOptions: { queries: { retry: false } } });
  render(
    <QueryClientProvider client={client}>
      <Providers>
        <RouterProvider router={router} />
      </Providers>
    </QueryClientProvider>,
  );
  return router;
}

const called = (command: string) => invoke.mock.calls.filter(([c]) => c === command).map(([, args]) => args);
const button = (name: string | RegExp) => screen.findByRole("button", { name });
const queued = () => {
  const { queue } = usePlayer.getState();
  return queue.order.map((i) => queue.items[i].videoId);
};

describe("Radio", () => {
  it("plays from an Album, an Artist and a Track", async () => {
    open("/album/MPRE1");
    fireEvent.click(await button("Radio"));
    await vi.waitFor(() => expect(queued()).toEqual(["x", "y"]));
    expect(called("radio_for")).toEqual([{ seed: { kind: "album", browseId: "MPRE1" }, exclude: [] }]);

    fireEvent.keyDown(await button("Options for Song a"), { key: "Enter" });
    fireEvent.click(await screen.findByRole("menuitem", { name: "Start radio" }));
    await vi.waitFor(() => expect(queued()).toEqual(["a", "x", "y"]));
    expect(called("radio_for").at(-1)).toEqual({ seed: { kind: "track", videoId: "a" }, exclude: [] });
  });

  it("leaves the Queue alone and says why when the network fails", async () => {
    replies.radio_for = { code: "network", message: "offline" };
    usePlayer.getState().playQueue([track("q")]);
    open("/artist/UC1");
    fireEvent.click(await button("Radio"));
    await vi.waitFor(() => expect(useUi.getState().toasts.at(-1)?.text).toContain("Network error"));
    expect(called("radio_for")).toEqual([{ seed: { kind: "artist", channelId: "UC1" }, exclude: [] }]);
    expect(queued()).toEqual(["q"]);
  });

  it("has Autoplay on until it is turned off, and can forget the learned taste", async () => {
    replies.settings_set = null;
    replies.taste_reset = null;
    open("/settings");
    const autoplay = await screen.findByRole("checkbox", { name: "Autoplay similar Tracks when the Queue ends" });
    expect(autoplay).toBeChecked();
    fireEvent.click(autoplay);
    await vi.waitFor(() => expect(autoplay).not.toBeChecked());
    expect((called("settings_set").at(-1) as { settings: { autoplayOff: boolean } }).settings.autoplayOff).toBe(true);
    fireEvent.click(screen.getByRole("button", { name: "Reset learned taste" }));
    await vi.waitFor(() => expect(called("taste_reset")).toHaveLength(1));
  });
});
