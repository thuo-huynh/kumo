import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { act, cleanup, fireEvent, render, screen, within } from "@testing-library/react";
import { createMemoryRouter, RouterProvider } from "react-router";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { Providers, routes } from "./App";
import { DEFAULT_SETTINGS, type Track } from "./lib/api";
import { loadDownloads, networkSeen, useDownloads, watchNetwork, type Download } from "./lib/downloads";
import i18n from "./lib/i18n";
import { emptyQueue } from "./lib/queue";
import { usePlayer } from "./player/store";
import { useSettings } from "./stores/settings";
import { useUi } from "./stores/ui";

const invoke = vi.hoisted(() => vi.fn());
vi.mock("@tauri-apps/api/core", () => ({ invoke, isTauri: () => false, convertFileSrc: (p: string) => p }));
vi.mock("@tauri-apps/api/event", () => ({ listen: async () => () => {} }));

const track = (id: string): Track => ({ videoId: id, title: `Song ${id}`, artists: ["Artist"], durationSec: 185 });
const download = (id: string, change: Partial<Download> = {}): Download => ({
  track: track(id),
  state: "done",
  bytes: 10,
  total: 10,
  error: null,
  byList: false,
  ...change,
});
const playlist = { id: "p1", name: "Mix", isLiked: false, trackCount: 2 };
let replies: Record<string, unknown>;

beforeEach(async () => {
  replies = {
    library_playlists_list: [playlist],
    library_playlist_get: { playlist, tracks: [track("a"), track("b")] },
    library_liked_list: [],
    downloads_list: [],
    downloads_offline: [],
    downloads_lists: [],
    downloads_usage: { downloads: 5 * 1024 * 1024, cache: 0, covers: 0, dir: "D:\\Kumo" },
    settings_set: null,
  };
  invoke.mockReset().mockImplementation(async (command: string) => replies[command]);
  usePlayer.setState({ queue: emptyQueue(), status: "idle", error: null, stream: null });
  useUi.setState({ toasts: [], nowPlaying: false, palette: false, mini: null, queueOpen: false, addingTrack: null });
  useSettings.setState({ ...DEFAULT_SETTINGS, language: "en", welcomed: true });
  await i18n.changeLanguage("en");
  networkSeen(true);
});

afterEach(async () => {
  cleanup();
  vi.useRealTimers();
  networkSeen(true);
  replies = {};
  await loadDownloads();
});

async function open(path: string) {
  await loadDownloads();
  const router = createMemoryRouter(routes, { initialEntries: [path] });
  const client = new QueryClient({ defaultOptions: { queries: { retry: false } } });
  render(
    <QueryClientProvider client={client}>
      <Providers>
        <RouterProvider router={router} />
      </Providers>
    </QueryClientProvider>,
  );
}

const called = (command: string) => invoke.mock.calls.filter(([c]) => c === command).map(([, args]) => args);
const button = (name: string | RegExp) => screen.findByRole("button", { name });

describe("Downloads", () => {
  it("downloads one Track from its menu, and shows it as downloaded", async () => {
    await open("/library/playlist/p1");
    fireEvent.keyDown(await button("Options for Song a"), { key: "Enter" });
    replies.downloads_list = [download("a")];
    fireEvent.click(await screen.findByRole("menuitem", { name: "Download" }));
    expect(called("downloads_add")).toEqual([{ tracks: [track("a")] }]);
    const row = (await screen.findAllByTestId("track-row"))[0];
    expect(await within(row).findByRole("img", { name: "Downloaded" })).toBeInTheDocument();
  });

  it("keeps a playlist offline and lets go of it again", async () => {
    await open("/library/playlist/p1");
    replies.downloads_lists = [{ owner: "playlist:p1", name: "Mix" }];
    replies.downloads_list = [download("a"), download("b", { state: "waiting", bytes: 0, byList: true })];
    fireEvent.click(await button("Keep offline"));
    expect(called("downloads_keep_list")).toEqual([
      { owner: "playlist:p1", name: "Mix", tracks: [track("a"), track("b")] },
    ]);
    fireEvent.click(await button(/Kept offline.*1 of 2/));
    expect(called("downloads_release_list")).toEqual([{ owner: "playlist:p1" }]);
  });

  it("lists what is under way, with pause, retry and removal", async () => {
    replies.downloads_list = [
      download("a"),
      download("b", { state: "waiting", bytes: 5 }),
      download("c", { state: "failed", error: "gone" }),
    ];
    await open("/library?tab=downloads");
    const active = await screen.findByRole("region", { name: "Not finished" });
    expect(within(active).getByText(/50%/)).toBeInTheDocument();
    expect(within(active).getByText("Could not download")).toBeInTheDocument();
    fireEvent.click(await button("Retry failed"));
    expect(called("downloads_retry")).toEqual([{ id: null }]);
    fireEvent.click(await button("Delete download: Song b"));
    expect(called("downloads_remove")).toEqual([{ ids: ["b"] }]);
    fireEvent.click(await button("Pause downloads"));
    expect(await button("Resume downloads")).toBeInTheDocument();
    expect(called("settings_set")[0].settings.downloadsPaused).toBe(true);
  });

  it("marks and skips what needs a network while there is none", async () => {
    replies.downloads_list = [download("b")];
    replies.downloads_offline = ["b"];
    replies.stream_resolve = { url: "u", mimeType: "audio/webm" };
    await open("/library/playlist/p1");
    act(() => networkSeen(false));
    expect(await screen.findByText(/Only downloaded Tracks can play/)).toBeInTheDocument();
    const [a, b] = await screen.findAllByTestId("track-row");
    expect(within(a).getByRole("img", { name: "Needs a network" })).toBeInTheDocument();
    expect(within(b).queryByRole("img", { name: "Needs a network" })).toBeNull();
    fireEvent.click(await button("Play all"));
    await vi.waitFor(() => expect(called("stream_resolve")).toEqual([{ videoId: "b", fresh: false }]));
  });

  it("asks before deleting everything, and sets the cache limit", async () => {
    replies.downloads_list = [download("a")];
    await open("/settings/data");
    expect(await screen.findByText("5.0 MB in use")).toBeInTheDocument();
    fireEvent.click(await button("Delete all downloads"));
    expect(called("downloads_clear")).toEqual([]);
    fireEvent.click(await button("Delete"));
    expect(called("downloads_clear")).toHaveLength(1);
    fireEvent.change(screen.getByLabelText(/Song cache/), { target: { value: "1024" } });
    expect(called("settings_set").at(-1).settings.songCacheMb).toBe(1024);
  });
});

describe("the network", () => {
  it("is believed gone for a while after a Track could not be reached", async () => {
    vi.useFakeTimers();
    const fails = watchNetwork(async () => {
      throw { code: "network", message: "" };
    });
    await expect(fails("a")).rejects.toBeTruthy();
    expect(useDownloads.getState().offline).toBe(true);
    vi.advanceTimersByTime(30_000);
    expect(useDownloads.getState().offline).toBe(false);
  });
});
