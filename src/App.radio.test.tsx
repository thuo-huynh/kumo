import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { act, cleanup, fireEvent, render, screen, within } from "@testing-library/react";
import { createMemoryRouter, RouterProvider } from "react-router";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { Providers, routes } from "./App";
import { DEFAULT_SETTINGS, type Track } from "./lib/api";
import i18n from "./lib/i18n";
import { emptyQueue } from "./lib/queue";
import { useBlend, useJam } from "./player/jamState";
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
    fireEvent.click(await button("Start radio"));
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
    fireEvent.click(await button("Start radio"));
    await vi.waitFor(() => expect(useUi.getState().toasts.at(-1)?.text).toContain("Network error"));
    expect(called("radio_for")).toEqual([{ seed: { kind: "artist", channelId: "UC1" }, exclude: [] }]);
    expect(queued()).toEqual(["q"]);
  });

  it("has Autoplay on until it is turned off, and can forget the learned taste", async () => {
    replies.settings_set = null;
    replies.taste_reset = null;
    open("/settings/playback");
    const autoplay = await screen.findByRole("switch", { name: "Autoplay similar Tracks when the Queue ends" });
    expect(autoplay).toBeChecked();
    fireEvent.click(autoplay);
    await vi.waitFor(() => expect(autoplay).not.toBeChecked());
    expect((called("settings_set").at(-1) as { settings: { autoplayOff: boolean } }).settings.autoplayOff).toBe(true);
    fireEvent.click(screen.getByRole("link", { name: "Data" }));
    fireEvent.click(await button("Reset"));
    await vi.waitFor(() => expect(called("taste_reset")).toHaveLength(1));
  });
});

describe("Radio builder", () => {
  const artists = [1, 2, 3, 4].map((n) => ({ channelId: `UC${n}`, name: `Band ${n}` }));

  it("takes up to five seeds, and sends them with the slider", async () => {
    replies.catalog_search = { songs: [track("s1"), track("s2")], albums: [], artists, playlists: [] };
    replies.radio_categories = [
      { group: "Moods & moments", title: "Chill", params: "p-chill" },
      { group: "Genres", title: "Rock", params: "p-rock" },
    ];
    replies.radio_build = [track("made")];
    open("/radio");
    const make = await button("Make radio");
    expect(make).toBeDisabled();
    const category = await screen.findByRole("combobox", { name: "Genre / mood" });
    fireEvent.change(category, { target: { value: "p-rock" } });
    fireEvent.change(screen.getByRole("searchbox"), { target: { value: "band" } });
    for (const n of [1, 2, 3, 4]) fireEvent.click(await button(`Add Band ${n}`));
    const sixth = await button("Add Song s1 · Artist");
    expect(sixth).toBeDisabled();
    expect(category).not.toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "Remove Band 4" }));
    fireEvent.click(sixth);
    const share = screen.getByRole("slider", { name: "Discovery" });
    for (let i = 0; i < 5; i++) fireEvent.keyDown(share, { key: "ArrowRight" });
    fireEvent.click(make);
    expect(await screen.findByText("Song made")).toBeInTheDocument();
    expect(called("radio_build")).toEqual([
      {
        seeds: [
          { kind: "category", params: "p-rock" },
          { kind: "artist", channelId: "UC1" },
          { kind: "artist", channelId: "UC2" },
          { kind: "artist", channelId: "UC3" },
          { kind: "track", videoId: "s1" },
        ],
        percentNew: 80,
      },
    ]);
  });
});


describe("Smart shuffle", () => {
  const panel = () => within(screen.getByRole("complementary", { name: "Queue" }));

  it("puts marked suggestions into the Queue, and takes them out again", async () => {
    replies.radio_enhance = [track("x"), track("y")];
    usePlayer.getState().playQueue(["a", "b", "c", "d", "e"].map(track));
    open("/settings");
    fireEvent.click(await button("Queue"));
    fireEvent.click(panel().getByRole("button", { name: "Smart shuffle" }));
    await vi.waitFor(() => expect(queued()).toEqual(["a", "b", "c", "d", "x", "e", "y"]));
    expect(called("radio_enhance")).toEqual([{ tracks: ["a", "b", "c", "d", "e"].map(track), count: 2 }]);
    expect(panel().getAllByRole("img", { name: "Suggested" })).toHaveLength(2);
    // One can be dropped on its own.
    fireEvent.click(panel().getByRole("button", { name: "Remove Song x from the Queue" }));
    expect(queued()).toEqual(["a", "b", "c", "d", "e", "y"]);
    fireEvent.click(panel().getByRole("button", { name: "Remove suggestions" }));
    expect(queued()).toEqual(["a", "b", "c", "d", "e"]);
  });

  it("shows them in a Library playlist without changing it", async () => {
    replies.radio_enhance = [track("x")];
    replies.library_playlist_get = {
      playlist: { id: "p1", name: "Mine", isLiked: false, trackCount: 2 },
      tracks: [track("a"), track("b")],
    };
    open("/library/playlist/p1");
    const toggle = await button("Smart shuffle");
    fireEvent.click(toggle);
    expect(await screen.findByText("Song x")).toBeInTheDocument();
    expect(screen.getByRole("img", { name: "Suggested" })).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "Play all" }));
    await vi.waitFor(() => expect(queued()).toEqual(["a", "b", "x"]));
    fireEvent.click(toggle);
    expect(screen.queryByText("Song x")).toBeNull();
    expect(called("library_playlist_add_track")).toEqual([]);
    expect(called("library_playlist_remove_track")).toEqual([]);
  });
});

describe("Blend", () => {
  const blend = { score: 72, names: ["An", "Bo"] as [string, string], tracks: [track("m")] };

  beforeEach(() => {
    useBlend.setState({ asked: false, offer: null, result: null });
    useJam.setState({ role: null, connected: false, guests: [], host: null, invite: null });
  });

  it("is asked for in a room of two, and waits for the other", async () => {
    replies.jam_blend = null;
    useJam.setState({ role: "host", connected: true });
    open("/settings/devices");
    const ask = await button("Blend our taste");
    expect(ask).toBeDisabled();
    act(() => useJam.setState({ guests: ["Bo"] }));
    act(() => useBlend.setState({ offer: "Bo" }));
    expect(screen.getByText("Bo wants to Blend. Press to agree.")).toBeInTheDocument();
    expect(called("jam_blend")).toEqual([]);
    fireEvent.click(ask);
    await vi.waitFor(() => expect(called("jam_blend")).toHaveLength(1));
    expect(screen.getByText(/Waiting for the other person/)).toBeInTheDocument();
    act(() => useBlend.setState({ asked: false, result: blend }));
    expect(screen.getByRole("heading", { name: "Blend of An and Bo" })).toBeInTheDocument();
    expect(screen.getByText("Taste match 72%")).toBeInTheDocument();
    fireEvent.click(screen.getByRole("link", { name: "Open the Blend" }));
    expect(await screen.findByText("Song m")).toBeInTheDocument();
  });

  it("is made from a friend's file", async () => {
    replies.blend_import = { score: 78, names: ["you", "Bo"], tracks: [track("m"), track("n")], sides: ["both", "second"], shared: ["Artist"] };
    open("/blend");
    fireEvent.click(await button("Open a friend's file"));
    expect(await screen.findByRole("heading", { name: "you and Bo" })).toBeInTheDocument();
    expect(called("blend_import")).toEqual([{ name: "you" }]);
    expect(screen.getByText("78%")).toBeInTheDocument();
    const [both, theirs] = await screen.findAllByTestId("track-row");
    expect(within(both).getByText("Both")).toBeInTheDocument();
    expect(within(theirs).getByText("Bo")).toBeInTheDocument();
    const shared = screen.getByRole("region", { name: "You both listen to" });
    expect(within(shared).getByRole("link", { name: /Artist/ })).toHaveAttribute("href", "/artist/UC1");
  });

  it("says when the file is not a taste file, and keeps the Blend there is", async () => {
    replies.blend_import = { code: "parse", message: "no" };
    useBlend.setState({ result: blend });
    open("/blend");
    fireEvent.click(await button("Open another friend's file"));
    expect(await screen.findByText("This is not a taste file from Kumo.")).toBeInTheDocument();
    expect(screen.getByRole("heading", { name: "An and Bo" })).toBeInTheDocument();
  });

  it("saves this side's taste to a file under a name", async () => {
    replies.blend_export = "C:\\Downloads\\kumo-taste.json";
    open("/blend");
    fireEvent.click(await button("Save my taste file"));
    const save = await button("Save file");
    expect(save).toBeDisabled();
    fireEvent.change(screen.getByRole("textbox", { name: "The name your friend sees" }), { target: { value: " An " } });
    fireEvent.click(save);
    expect(await screen.findByText(/kumo-taste\.json\. Send this file/)).toBeInTheDocument();
    expect(called("blend_export")).toEqual([{ name: "An" }]);
  });

  it("can still be saved after the room is left", async () => {
    replies.smart_lists_save = { id: "p9", name: "x", isLiked: false, trackCount: 1 };
    useBlend.setState({ result: blend });
    open("/blend");
    fireEvent.click(await button("Save as Library playlist"));
    await vi.waitFor(() => expect(called("smart_lists_save")).toEqual([{ name: "Blend of An and Bo", tracks: [track("m")] }]));
  });
});
