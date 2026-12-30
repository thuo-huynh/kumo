import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { act, cleanup, fireEvent, render, screen, within } from "@testing-library/react";
import { createMemoryRouter, RouterProvider } from "react-router";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { Providers, routes } from "./App";
import { TitleBar } from "./components/TitleBar";
import { api, ApiError, DEFAULT_SETTINGS, toApiError, type Settings, type Track } from "./lib/api";
import { contrast } from "./lib/color";
import i18n from "./lib/i18n";
import { takeInvite } from "./player/invites";
import { useJam } from "./player/jam";
import { useRemoteOutput } from "./player/remote";
import { usePlayer, useProgress } from "./player/store";
import { loadSettings, updateSettings, useSettings } from "./stores/settings";
import { useUi } from "./stores/ui";
import { emptyQueue } from "./lib/queue";

const invoke = vi.hoisted(() => vi.fn());
vi.mock("@tauri-apps/api/core", () => ({ invoke, isTauri: () => false, convertFileSrc: (p: string) => p }));
vi.mock("@tauri-apps/api/event", () => ({ listen: async () => () => {} }));

const track = (id: string): Track => ({
  videoId: id,
  title: `Song ${id}`,
  artists: ["Artist"],
  artistId: "UC1",
  album: { browseId: "MPRE1", title: "Record" },
  durationSec: 185,
});
const album = { browseId: "MPRE1", title: "Record", artists: ["Artist"], kind: "album" as const };
const playlist = { id: "p1", name: "Mix", isLiked: false, trackCount: 2 };
const liked = { id: "liked", name: "Liked Songs", isLiked: true, trackCount: 0 };

let replies: Record<string, unknown>;

function reply() {
  return async (command: string, args?: Record<string, unknown>) => {
    const value = replies[command];
    if (value instanceof Error || (value as { code?: string })?.code) throw value;
    return typeof value === "function" ? value(args) : value;
  };
}

beforeEach(async () => {
  replies = {
    catalog_cached: null,
    catalog_home: [
      {
        title: "Picks",
        items: [
          { type: "track", ...track("a") },
          { type: "album", ...album },
          { type: "artist", channelId: "UC1", name: "Artist" },
          { type: "playlist", playlistId: "PL1", title: "Public list" },
        ],
      },
    ],
    catalog_album: { album, tracks: [track("a"), track("b")] },
    catalog_artist: {
      artist: { channelId: "UC1", name: "Artist" },
      topSongs: [track("a")],
      albums: [album],
      singles: [],
    },
    catalog_playlist: { playlist: { playlistId: "PL1", title: "Public list" }, tracks: [track("c")] },
    catalog_search: { songs: [track("s")], albums: [album], artists: [], playlists: [] },
    stream_resolve: { url: "u", mimeType: "audio/webm" },
    library_liked_list: [],
    library_liked_toggle: { liked: true },
    library_playlists_list: [liked, playlist],
    library_playlist_get: { playlist, tracks: [track("a"), track("b")] },
    library_saved_albums_list: [],
    library_followed_artists_list: [],
    library_playlist_create: playlist,
    library_playlist_add_track: true,
    settings_set: null,
  };
  invoke.mockReset().mockImplementation(reply());
  usePlayer.setState({ queue: emptyQueue(), status: "idle", error: null, stream: null });
  useProgress.setState({ positionSec: 0, durationSec: 0 });
  useUi.setState({ toasts: [], nowPlaying: false, palette: false, mini: null, queueOpen: false, addingTrack: null, aboutTrack: null, jam: false, jamCode: "" });
  useSettings.setState({ ...DEFAULT_SETTINGS, language: "en", welcomed: true });
  await i18n.changeLanguage("en");
});

afterEach(() => {
  cleanup();
  vi.useRealTimers();
});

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
const openMenu = async (name: string) => {
  fireEvent.keyDown(await button(name), { key: "Enter" });
};

describe("api facade", () => {
  it("turns IPC failures into typed errors", async () => {
    replies.catalog_home = { code: "network", message: "offline" };
    await expect(api.home("en", "US")).rejects.toMatchObject({ code: "network", message: "offline" });
    expect(toApiError("boom")).toBeInstanceOf(ApiError);
    expect(toApiError("boom").code).toBe("internal");
  });
});

describe("Home", () => {
  it("renders shelves with every card type and plays a Track", async () => {
    open("/");
    expect(await screen.findByRole("heading", { name: "Picks" })).toBeInTheDocument();
    expect(screen.getByRole("link", { name: /Record/ })).toHaveAttribute("href", "/album/MPRE1");
    expect(screen.getByRole("link", { name: /Public list/ })).toHaveAttribute("href", "/playlist/PL1");
    fireEvent.click(screen.getByRole("button", { name: /Song a.*Artist/ }));
    await vi.waitFor(() => expect(called("stream_resolve")).toEqual([{ videoId: "a", fresh: false }]));
  });

  it("shows an error with retry", async () => {
    const ok = replies.catalog_home;
    replies.catalog_home = { code: "network", message: "offline" };
    open("/");
    expect(await screen.findByRole("alert")).toHaveTextContent("Network error");
    replies.catalog_home = ok;
    fireEvent.click(screen.getByRole("button", { name: "Retry" }));
    expect(await screen.findByRole("heading", { name: "Picks" })).toBeInTheDocument();
  });

  it("shows the saved copy when the network fails", async () => {
    replies.catalog_cached = replies.catalog_home;
    replies.catalog_home = { code: "network", message: "offline" };
    open("/");
    expect(await screen.findByText(/saved copy/)).toBeInTheDocument();
    expect(screen.getByRole("heading", { name: "Picks" })).toBeInTheDocument();
  });

  it("prefetches a card only after hovering long enough", async () => {
    open("/");
    const card = await screen.findByRole("link", { name: /Record/ });
    vi.useFakeTimers();
    fireEvent.mouseEnter(card);
    act(() => vi.advanceTimersByTime(100));
    fireEvent.mouseLeave(card);
    act(() => vi.advanceTimersByTime(500));
    expect(called("catalog_album")).toEqual([]);
    fireEvent.mouseEnter(card);
    act(() => vi.advanceTimersByTime(200));
    expect(called("catalog_album")).toEqual([{ browseId: "MPRE1" }]);
  });
});

describe("Catalog pages", () => {
  it("Album: plays from a row, plays all, and saves", async () => {
    open("/album/MPRE1");
    fireEvent.click(await button("Play Song b"));
    expect(usePlayer.getState().queue.items).toHaveLength(2);
    expect(usePlayer.getState().queue.position).toBe(1);
    fireEvent.click(screen.getByRole("button", { name: "Play all" }));
    expect(usePlayer.getState().queue.position).toBe(0);
    fireEvent.click(screen.getByRole("button", { name: "Save album" }));
    await vi.waitFor(() => expect(called("library_saved_album_toggle")).toEqual([{ album }]));
  });

  it("Album: a Saved album keeps its header offline", async () => {
    replies.catalog_album = { code: "network", message: "offline" };
    replies.library_saved_albums_list = [album];
    open("/album/MPRE1");
    expect(await screen.findByRole("heading", { name: "Record" })).toBeInTheDocument();
    expect(await screen.findByRole("alert")).toHaveTextContent("Network error");
  });

  it("Artist: shows top songs and albums, and follows", async () => {
    open("/artist/UC1");
    expect(await screen.findByRole("heading", { name: "Top songs" })).toBeInTheDocument();
    expect(screen.getByRole("heading", { name: "Albums" })).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "Follow" }));
    await vi.waitFor(() => expect(called("library_followed_artist_toggle")).toHaveLength(1));
  });

  it("Catalog playlist: shows its Tracks and not_found", async () => {
    open("/playlist/PL1");
    expect(await screen.findByText("Song c")).toBeInTheDocument();
    cleanup();
    replies.catalog_playlist = { code: "not_found", message: "gone" };
    open("/playlist/PL2");
    expect(await screen.findByRole("alert")).toHaveTextContent("Not found");
  });

  it("Search: debounces into the URL and switches filters", async () => {
    const router = open("/search");
    const box = await screen.findByRole("searchbox");
    fireEvent.change(box, { target: { value: "oa" } });
    fireEvent.change(box, { target: { value: "oasis" } });
    expect(called("catalog_search")).toEqual([]);
    expect(await screen.findByText("Song s")).toBeInTheDocument();
    expect(router.state.location.search).toBe("?q=oasis");
    expect(called("catalog_search")).toEqual([{ query: "oasis", filter: undefined }]);
    fireEvent.mouseDown(screen.getByRole("tab", { name: "Albums" }), { button: 0 });
    await vi.waitFor(() => expect(called("catalog_search")).toContainEqual({ query: "oasis", filter: "albums" }));
  });

  it("Search: records only when asked, then finds the song it heard", async () => {
    replies.recognize_start = { title: "Hello", artist: "Adele" };
    const router = open("/search");
    fireEvent.click(await button("Recognize what is playing"));
    expect(await screen.findByText(/only its audio fingerprint/)).toBeInTheDocument();
    expect(called("recognize_start")).toEqual([]);
    fireEvent.click(screen.getByRole("radio", { name: "Microphone" }));
    fireEvent.click(await button("Start listening"));
    expect(screen.getByText("Recording…")).toBeInTheDocument();
    fireEvent.click(await button("Find in the Catalog"));
    expect(called("recognize_start")).toEqual([{ source: "microphone" }]);
    await vi.waitFor(() => expect(router.state.location.search).toBe("?q=Hello+Adele"));
  });

  it("Search: closing the dialog stops the recording", async () => {
    invoke.mockImplementation((command: string) =>
      command === "recognize_start" ? new Promise(() => {}) : reply()(command),
    );
    open("/search");
    fireEvent.click(await button("Recognize what is playing"));
    fireEvent.click(await button("Start listening"));
    fireEvent.keyDown(screen.getByRole("dialog"), { key: "Escape" });
    await vi.waitFor(() => expect(called("recognize_stop")).toHaveLength(1));
  });
});

describe("Track menu and Queue", () => {
  it("adds from the menu and manages the Queue panel", async () => {
    open("/album/MPRE1");
    fireEvent.click(await button("Play Song a"));
    await openMenu("Options for Song b");
    fireEvent.click(await screen.findByRole("menuitem", { name: "Play next" }));
    expect(usePlayer.getState().queue.order).toHaveLength(3);
    fireEvent.click(screen.getByRole("button", { name: "Queue" }));
    const panel = screen.getByRole("complementary", { name: "Queue" });
    expect(within(panel).getAllByRole("button", { name: /Jump to/ })).toHaveLength(3);
    fireEvent.click(within(panel).getAllByRole("button", { name: "Remove Song b from the Queue" })[0]);
    expect(within(panel).getAllByRole("button", { name: /Jump to/ })).toHaveLength(2);
    fireEvent.click(within(panel).getByRole("button", { name: "Jump to Song b" }));
    expect(usePlayer.getState().queue.position).toBe(1);
  });

  it("adds a Track to a Library playlist", async () => {
    open("/album/MPRE1");
    await openMenu("Options for Song a");
    fireEvent.click(await screen.findByRole("menuitem", { name: "Add to Library playlist" }));
    fireEvent.click(await within(await screen.findByRole("dialog")).findByRole("button", { name: "Mix" }));
    expect(await screen.findByText("Added to Mix")).toBeInTheDocument();
    expect(called("library_playlist_add_track")).toEqual([{ id: "p1", track: track("a") }]);
  });

  it("announces Play next, Add to queue and a failed playback in a toast", async () => {
    open("/album/MPRE1");
    await openMenu("Options for Song b");
    fireEvent.click(await screen.findByRole("menuitem", { name: "Play next" }));
    expect(await screen.findByText("Play next: Song b")).toBeInTheDocument();
    await openMenu("Options for Song a");
    fireEvent.click(await screen.findByRole("menuitem", { name: "Add to queue" }));
    expect(await screen.findByText("Added to the Queue: Song a")).toBeInTheDocument();
    replies.stream_resolve = { code: "stream", message: "nope" };
    fireEvent.click(await button("Play Song a"));
    await vi.waitFor(() => expect(useUi.getState().toasts.map((t) => t.tone)).toContain("error"));
    // Changing language must not announce the same failure again.
    await act(() => i18n.changeLanguage("vi"));
    expect(useUi.getState().toasts.filter((t) => t.tone === "error")).toHaveLength(1);
  });

  it("names the icon controls in tooltips", async () => {
    open("/album/MPRE1");
    fireEvent.focus(await button("Options for Song a"));
    expect(await screen.findByRole("tooltip")).toHaveTextContent("Options for Song a");
  });

  it("likes a Track from its row", async () => {
    open("/album/MPRE1");
    const likes = await screen.findAllByRole("button", { name: "Like" });
    replies.library_liked_list = [track("a")];
    fireEvent.click(likes[0]);
    expect(await screen.findByRole("button", { name: "Unlike" })).toBeInTheDocument();
  });
});

describe("Library", () => {
  it("creates, renames and deletes a Library playlist", async () => {
    open("/library");
    expect(await within(await screen.findByRole("main")).findByRole("link", { name: /Liked Songs/ })).toHaveAttribute("href", "/liked");
    expect(screen.queryByRole("button", { name: "Options for playlist Liked Songs" })).toBeNull();

    fireEvent.click(within(screen.getByRole("main")).getByRole("button", { name: "New playlist" }));
    const create = await screen.findByRole("dialog");
    fireEvent.click(within(create).getByRole("button", { name: "Create" }));
    expect(within(create).getByRole("alert")).toHaveTextContent("Enter a playlist name");
    fireEvent.change(within(create).getByRole("textbox"), { target: { value: "Road" } });
    fireEvent.click(within(create).getByRole("button", { name: "Create" }));
    await vi.waitFor(() => expect(called("library_playlist_create")).toEqual([{ name: "Road" }]));

    await openMenu("Options for playlist Mix");
    fireEvent.click(await screen.findByRole("menuitem", { name: "Rename" }));
    const rename = await screen.findByRole("dialog");
    fireEvent.change(within(rename).getByRole("textbox"), { target: { value: "Calm" } });
    fireEvent.click(within(rename).getByRole("button", { name: "Rename" }));
    await vi.waitFor(() => expect(called("library_playlist_rename")).toEqual([{ id: "p1", name: "Calm" }]));

    await openMenu("Options for playlist Mix");
    fireEvent.click(await screen.findByRole("menuitem", { name: "Delete" }));
    expect(called("library_playlist_delete")).toEqual([]);
    fireEvent.click(within(await screen.findByRole("alertdialog")).getByRole("button", { name: "Delete" }));
    await vi.waitFor(() => expect(called("library_playlist_delete")).toEqual([{ id: "p1" }]));
  });

  it("reorders and removes Tracks in a Library playlist", async () => {
    open("/library/playlist/p1");
    fireEvent.click((await screen.findAllByRole("button", { name: "Move down" }))[0]);
    await vi.waitFor(() => expect(called("library_playlist_reorder")).toEqual([{ id: "p1", videoIds: ["b", "a"] }]));
    fireEvent.click(screen.getAllByRole("button", { name: "Remove from playlist" })[1]);
    await vi.waitFor(() =>
      expect(called("library_playlist_remove_track")).toEqual([{ id: "p1", videoId: "b" }]),
    );
  });
});

describe("Settings", () => {
  it("asks NetEase for lyrics only when it is chosen", async () => {
    open("/settings/playback");
    const order = await screen.findByLabelText("Lyrics sources");
    expect(order).toHaveValue("lrclib");
    expect(within(order).getAllByRole("option")).toHaveLength(5);
    fireEvent.change(order, { target: { value: "neteaselrclib" } });
    await vi.waitFor(() => expect(useSettings.getState().lyricsOrder).toBe("neteaselrclib"));
  });

  it("applies language and Theme at once and saves them", async () => {
    open("/settings");
    fireEvent.click(await screen.findByRole("radio", { name: "Light" }));
    expect(document.documentElement.dataset.theme).toBe("light");
    fireEvent.click(screen.getByRole("radio", { name: "Follow Windows" }));
    expect(document.documentElement.dataset.theme).toBe("dark");
    fireEvent.click(screen.getByRole("link", { name: "Playback" }));
    fireEvent.click(await screen.findByRole("radio", { name: "Tiếng Việt" }));
    expect(await screen.findByRole("heading", { name: "Cài đặt" })).toBeInTheDocument();
    expect(called("settings_set").at(-1)).toEqual({
      settings: { ...DEFAULT_SETTINGS, language: "vi", theme: "system", accentMode: "fixed", welcomed: true, windowColor: "#0C0B0A" },
    });
  });

  it("saves the Windows options, and offers start hidden only with autostart", async () => {
    open("/settings/playback");
    const hidden = await screen.findByRole("switch", { name: "Stay in the tray when started with Windows" });
    expect(hidden).toBeDisabled();
    fireEvent.click(screen.getByRole("switch", { name: "Start with Windows" }));
    expect(hidden).toBeEnabled();
    expect(called("settings_set").at(-1)).toMatchObject({ settings: { autostart: true } });
  });

  it("turns global hotkeys back off and names the key another program holds", async () => {
    replies.settings_set = { code: "hotkey_taken", message: "Ctrl+Alt+Space" };
    open("/settings/keys");
    const toggle = await screen.findByRole("switch", { name: /Global hotkeys/ });
    fireEvent.click(toggle);
    await vi.waitFor(() => expect(useUi.getState().toasts.at(-1)?.text).toContain("Ctrl+Alt+Space"));
    expect(toggle).not.toBeChecked();
    // Trying again does not pile up the same notice.
    fireEvent.click(toggle);
    await vi.waitFor(() => expect(called("settings_set")).toHaveLength(2));
    await vi.waitFor(() => expect(toggle).not.toBeChecked());
    expect(useUi.getState().toasts).toHaveLength(1);
  });

  it("keeps global hotkeys on and names the one another program holds", async () => {
    replies.hotkeys_taken = () => (useSettings.getState().globalHotkeys ? ["Ctrl+Alt+Space"] : []);
    open("/settings/keys");
    const toggle = await screen.findByRole("switch", { name: /Global hotkeys/ });
    expect(screen.queryByText(/Another program is using/)).toBeNull();
    fireEvent.click(toggle);
    expect(await screen.findByText(/Another program is using Ctrl\+Alt\+Space/)).toBeInTheDocument();
    expect(toggle).toBeChecked();
    fireEvent.click(toggle);
    await vi.waitFor(() => expect(screen.queryByText(/Another program is using/)).toBeNull());
  });

  it("derives the Accent from the cover and returns to the Theme's", async () => {
    replies.accent_from_cover = { base: "#ff0000" };
    open("/settings");
    act(() => usePlayer.setState({ queue: { ...emptyQueue(), items: [{ ...track("a"), thumbnailUrl: "c" }], order: [0] } }));
    fireEvent.click(await screen.findByRole("radio", { name: "From cover art" }));
    const accent = () => document.documentElement.style.getPropertyValue("--k-accent-base");
    await vi.waitFor(() => expect(accent()).toMatch(/^#f7/)); // Paler than the cover, to read on the glow.
    expect(contrast(accent(), "#0C0B0A")).toBeGreaterThan(4.5);
    fireEvent.click(screen.getByRole("radio", { name: "The Theme's" }));
    expect(accent()).toBe("#DDFF47");
  });
});

describe("Now Playing", () => {
  const lines = [
    { timeMs: 1000, text: "First line" },
    { timeMs: 5000, text: "Second line" },
  ];
  const show = async () => {
    open("/album/MPRE1");
    fireEvent.click(await button("Play Song a"));
    fireEvent.click(screen.getByRole("button", { name: "Open Now Playing" }));
    return screen.getByRole("dialog", { name: "Now Playing" });
  };

  beforeEach(() => {
    replies.lyrics_get = { status: "synced", lines, offsetMs: 0 };
    replies.lyrics_set_offset = null;
    replies.lyrics_set_disabled = null;
    replies.lyrics_import = null;
  });

  it("opens from the player bar and closes with Escape", async () => {
    const view = await show();
    expect(within(view).getByRole("heading", { name: "Song a" })).toBeInTheDocument();
    fireEvent.keyDown(window, { key: "Escape" });
    expect(screen.queryByRole("dialog", { name: "Now Playing" })).toBeNull();
  });

  it("marks the sung line, seeks on a click and shifts the offset", async () => {
    await show();
    await screen.findByRole("button", { name: "First line" });
    act(() => useProgress.setState({ positionSec: 6 }));
    expect(screen.getByRole("button", { name: "Second line" })).toHaveAttribute("aria-current", "true");
    const seek = vi.spyOn(usePlayer.getState(), "seek");
    fireEvent.click(screen.getByRole("button", { name: "First line" }));
    expect(seek).toHaveBeenCalledWith(1);
    seek.mockRestore();
    fireEvent.click(screen.getByRole("button", { name: "Lyrics 0.5 s later" }));
    await vi.waitFor(() => expect(called("lyrics_set_offset")).toEqual([{ videoId: "a", offsetMs: 500 }]));
  });

  it("offers Latin letters for another script and shows them under each line", async () => {
    replies.lyrics_get = { status: "synced", lines: [{ timeMs: 1000, text: "사랑해" }], offsetMs: 0 };
    replies.lyrics_romanize = ["saranghae"];
    replies.settings_set = null;
    await show();
    await screen.findByRole("button", { name: "사랑해" });
    expect(screen.queryByText("saranghae")).toBeNull();
    fireEvent.click(screen.getByRole("button", { name: "Romanize" }));
    expect(await screen.findByText("saranghae")).toBeInTheDocument();
    expect(called("lyrics_romanize")).toEqual([{ lines: ["사랑해"] }]);
  });

  it("times typed lines by tapping and saves them", async () => {
    replies.lyrics_get = { status: "none", lines: [], offsetMs: 0 };
    await show();
    await openMenu("Wrong lyrics?");
    fireEvent.click(await screen.findByRole("menuitem", { name: "Time the lines" }));
    fireEvent.change(screen.getByLabelText("Lyrics, one line each"), {
      target: { value: "one\ntwo" },
    });
    fireEvent.click(screen.getByRole("button", { name: "Start timing" }));
    expect(screen.getByRole("button", { name: "Save" })).toBeDisabled();
    fireEvent.click(screen.getByRole("button", { name: "Mark this line" }));
    fireEvent.click(screen.getByRole("button", { name: "Mark this line" }));
    fireEvent.change(screen.getByLabelText("Time of “two”"), {
      target: { value: "0:05.5" },
    });
    fireEvent.click(screen.getByRole("button", { name: "Save" }));
    await vi.waitFor(() => expect(called("lyrics_set_offset")).toEqual([{ videoId: "a", offsetMs: 0 }]));
    expect(called("lyrics_import")[0]).toMatchObject({ videoId: "a" });
    expect((called("lyrics_import")[0] as { text: string }).text).toMatch(/^\[00:..\...\] one\n\[00:05\.50\] two$/);
  });

  it("publishes lyrics only after a confirmation", async () => {
    await show();
    await openMenu("Wrong lyrics?");
    fireEvent.click(await screen.findByRole("menuitem", { name: "Time the lines" }));
    expect(screen.queryByRole("button", { name: "Publish to LRCLIB" })).toBeNull();
    fireEvent.click(screen.getByRole("button", { name: "Start timing" }));
    fireEvent.click(screen.getByRole("button", { name: "Save" }));
    fireEvent.click(await button("Publish to LRCLIB"));
    expect(called("lyrics_publish")).toEqual([]);
    fireEvent.click(await screen.findByRole("button", { name: "Publish" }));
    await vi.waitFor(() => expect(called("lyrics_publish")).toHaveLength(1));
  });

  it("splits the sung line into its words", async () => {
    const words = [
      { timeMs: 0, text: "One " },
      { timeMs: 900_000, text: "two" },
    ];
    replies.lyrics_get = { status: "synced", lines: [{ timeMs: 0, text: "One two", words }], offsetMs: 0 };
    await show();
    expect(await screen.findByText("One")).toHaveClass("text-accent");
    expect(screen.getByText("two")).not.toHaveClass("text-accent");
  });

  it("says when there are no lyrics", async () => {
    replies.lyrics_get = { status: "none", lines: [], offsetMs: 0 };
    await show();
    expect(await screen.findByText("No lyrics found.")).toBeInTheDocument();
  });

  it("says whose words they are, and when they are of another recording", async () => {
    replies.lyrics_get = { status: "plain", lines: [], plain: "One\nTwo", offsetMs: 0, credit: "LyricFind", otherSec: 227 };
    await show();
    expect(await screen.findByText(/Words of the 03:47 recording/)).toBeInTheDocument();
    expect(screen.getByText("Lyrics from LyricFind, by way of YouTube Music")).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Karaoke" })).toBeNull();
  });

  it("fits the times of the song to a music video that is playing", async () => {
    const plain = { status: "plain", lines: [], plain: "First line", offsetMs: 0, otherSec: 227, fits: true };
    replies.lyrics_get = plain;
    replies.lyrics_fit_stop = null;
    let answer = (_: string) => {};
    const other = reply();
    invoke.mockImplementation((command: string) =>
      command === "lyrics_fit" ? new Promise((done) => (answer = done)) : other(command),
    );
    await show();
    act(() => usePlayer.setState({ status: "playing" }));
    expect(await screen.findByText(/Kumo is timing the lines/)).toBeInTheDocument();
    // A pause does not start it over.
    act(() => usePlayer.setState({ status: "paused" }));
    act(() => usePlayer.setState({ status: "playing" }));
    expect(called("lyrics_fit")).toHaveLength(1);
    replies.lyrics_get = { status: "synced", lines, offsetMs: 0 };
    act(() => answer("fitted"));
    expect(await screen.findByRole("button", { name: "Second line" })).toBeInTheDocument();
  });

  it("says what is needed to time a music video, and leaves it alone when turned off", async () => {
    replies.lyrics_get = { status: "plain", lines: [], plain: "First line", offsetMs: 0, otherSec: 227, fits: true };
    replies.lyrics_fit = "unheard";
    replies.lyrics_fit_stop = null;
    await show();
    act(() => usePlayer.setState({ status: "playing" }));
    expect(await screen.findByText(/choose the Native engine/)).toBeInTheDocument();
    act(() => useSettings.setState({ lyricsFitOff: true }));
    expect(screen.getByText(/They cannot follow/)).toBeInTheDocument();
    expect(called("lyrics_fit_stop")).toEqual([{ videoId: "a" }]);
    expect(called("lyrics_fit")).toHaveLength(1);
  });

  it("shows a lyrics network error with retry", async () => {
    replies.lyrics_get = { code: "network", message: "offline" };
    await show();
    expect(await screen.findByRole("alert")).toHaveTextContent("Network error");
  });

  it("turns lyrics off and loads an .lrc file", async () => {
    await show();
    await openMenu("Wrong lyrics?");
    fireEvent.click(await screen.findByRole("menuitem", { name: "Turn off for this Track" }));
    await vi.waitFor(() => expect(called("lyrics_set_disabled")).toEqual([{ videoId: "a", disabled: true }]));
    const input = screen.getByLabelText("Load an .lrc file", { selector: "input" });
    fireEvent.change(input, { target: { files: [{ text: async () => "[00:01]x" }] } });
    await vi.waitFor(() => expect(called("lyrics_import")).toEqual([{ videoId: "a", text: "[00:01]x" }]));
  });

  it("stays open when Escape closes the list of a dropdown in it", async () => {
    const view = await show();
    const list = view.appendChild(document.createElement("select"));
    fireEvent.keyDown(list.appendChild(document.createElement("option")), { key: "Escape" });
    expect(screen.getByRole("dialog", { name: "Now Playing" })).toBe(view);
    list.remove();
  });

  it("switches karaoke and leaves it with Escape before closing", async () => {
    const view = await show();
    fireEvent.click(await button("Karaoke"));
    expect(within(view).queryByRole("heading", { name: "Song a" })).toBeNull();
    fireEvent.keyDown(window, { key: "Escape" });
    expect(within(view).getByRole("heading", { name: "Song a" })).toBeInTheDocument();
  });
});

describe("Keyboard, Command palette and Mini player", () => {
  const press = (key: string, more: object = {}, target: Element = document.body) =>
    fireEvent.keyDown(target, { key, ...more });

  it("opens the palette with Ctrl+K, runs a command and goes to a page", async () => {
    const router = open("/");
    await screen.findByRole("heading", { name: "Picks" });
    press("k", { ctrlKey: true });
    const box = await screen.findByRole("combobox");
    fireEvent.change(box, { target: { value: "settings" } });
    fireEvent.keyDown(box, { key: "Enter" });
    await vi.waitFor(() => expect(router.state.location.pathname).toBe("/settings"));
    expect(screen.queryByRole("combobox", { name: "Command palette" })).toBeNull();
  });

  it("plays a Track found in the palette", async () => {
    open("/");
    await screen.findByRole("heading", { name: "Picks" });
    press("k", { ctrlKey: true });
    fireEvent.change(await screen.findByRole("combobox"), { target: { value: "Song" } });
    fireEvent.click(await screen.findByRole("option", { name: /Song s/ }));
    await vi.waitFor(() => expect(called("stream_resolve")).toEqual([{ videoId: "s", fresh: false }]));
  });

  it("uses shortcuts, but not while typing, and rebinds them with a conflict warning", async () => {
    open("/settings/keys");
    fireEvent.click(await button("Change the key for Queue"));
    press("n", {}, screen.getByRole("button", { name: "Change the key for Queue" }));
    expect(useUi.getState().toasts.at(-1)?.text).toBe("N is already used by Now Playing");
    fireEvent.click(screen.getByRole("button", { name: "Change the key for Queue" }));
    press("j", {}, screen.getByRole("button", { name: "Change the key for Queue" }));
    expect(called("settings_set").at(-1)).toMatchObject({ settings: { shortcuts: { queue: "J" } } });
    press("j");
    expect(useUi.getState().queueOpen).toBe(true);
    const box = document.createElement("input");
    document.body.append(box);
    press("j", {}, box);
    expect(useUi.getState().queueOpen).toBe(true);
    box.remove();
  });

  it("switches to the Mini player and back with the Queue intact", async () => {
    open("/album/MPRE1");
    fireEvent.click(await button("Play Song a"));
    press("m", { ctrlKey: true });
    const region = screen.getByRole("region", { name: "Mini player" });
    // The window is dragged by the cover and the title too, not only the space around them.
    const drag = '[data-tauri-drag-region="deep"]';
    expect(within(region).getByRole("img", { name: "Record" }).closest(drag)).not.toBeNull();
    expect(within(region).getByText("Song a").closest(drag)).not.toBeNull();
    expect(within(region).getByRole("button", { name: "Next" }).closest(drag)).toBeNull();
    fireEvent.click(within(region).getByRole("button", { name: "Square" }));
    expect(useUi.getState().mini).toBe("square");
    fireEvent.click(within(region).getByRole("button", { name: "Back to the full window" }));
    expect(screen.queryByRole("region", { name: "Mini player" })).toBeNull();
    expect(usePlayer.getState().queue.items).toHaveLength(2);
  });
});

describe("Themes and personalization", () => {
  it("applies a preset and rejects a broken theme file", async () => {
    open("/settings");
    fireEvent.click(await button("Nord"));
    expect(document.documentElement.style.getPropertyValue("--k-bg-base")).toBe("#2E3440");
    fireEvent.change(screen.getByLabelText("Import theme", { selector: "input" }), {
      target: { files: [{ text: async () => '{"name":"x","base":"dark","keys":{"accent":"url(x)"}}' }] },
    });
    await vi.waitFor(() => expect(useUi.getState().toasts.at(-1)?.text).toBe("That theme file is not valid."));
    expect(document.documentElement.style.getPropertyValue("--k-bg-base")).toBe("#2E3440");
    fireEvent.click(await button("Paper"));
    expect(document.documentElement.dataset.theme).toBe("light");
    fireEvent.click(screen.getByRole("radio", { name: "Dark" }));
    expect(document.documentElement.style.getPropertyValue("--k-bg-base")).toBe("#2E3440");
  });

  it("wears the chosen dark or light Theme as Windows switches", async () => {
    let isDark = true;
    const changed = new Set<() => void>();
    vi.stubGlobal("matchMedia", () => ({
      get matches() {
        return isDark;
      },
      addEventListener: (_: string, f: () => void) => changed.add(f),
      removeEventListener: (_: string, f: () => void) => changed.delete(f),
    }));
    replies.settings_get = { ...DEFAULT_SETTINGS, language: "en", theme: "system", darkTheme: "nord", lightTheme: "snow", welcomed: true };
    await act(loadSettings);
    const background = () => document.documentElement.style.getPropertyValue("--k-bg-base");
    expect(background()).toBe("#2E3440");
    isDark = false;
    act(() => changed.forEach((f) => f()));
    expect(background()).toBe("#ECEFF4");
    // Choosing a dark Theme now fills its place without leaving the light one.
    open("/settings");
    fireEvent.click(await button("Dusk"));
    expect(background()).toBe("#ECEFF4");
    expect(useSettings.getState()).toMatchObject({ theme: "system", darkTheme: "dusk", lightTheme: "snow" });
    vi.unstubAllGlobals();
  });

  it("hides a Home shelf and pins an Album", async () => {
    open("/");
    fireEvent.click(await screen.findByRole("link", { name: "Customize" }));
    fireEvent.click(await screen.findByRole("switch", { name: "Picks" }));
    fireEvent.click(screen.getByRole("link", { name: "Done" }));
    expect(screen.queryByRole("heading", { name: "Picks" })).toBeNull();
    cleanup();
    open("/album/MPRE1");
    fireEvent.click(await button("Pin to Home"));
    cleanup();
    open("/");
    expect(await screen.findByRole("heading", { name: "Pinned" })).toBeInTheDocument();
  });

  it("collapses the sidebar with Ctrl+B and takes a dropped Track", async () => {
    open("/album/MPRE1");
    await button("Play Song a");
    fireEvent.keyDown(document.body, { key: "b", ctrlKey: true });
    expect(await button("Expand the sidebar")).toBeInTheDocument();
    const target = await screen.findByRole("link", { name: "Mix" });
    fireEvent.drop(target, { dataTransfer: { getData: () => JSON.stringify(track("a")) } });
    await vi.waitFor(() => expect(called("library_playlist_add_track")).toEqual([{ id: "p1", track: track("a") }]));
  });

  it("marks the page showing in the collapsed sidebar", async () => {
    useSettings.setState({ sidebarCollapsed: true });
    open("/library/playlist/p1");
    const here = await screen.findByRole("link", { name: "Mix" });
    const other = screen.getByRole("link", { name: "Home" });
    expect(here).toHaveClass("justify-center", "bg-overlay-selected");
    expect(other).toHaveClass("justify-center");
    expect(other).not.toHaveClass("bg-overlay-selected");
  });

  it("filters and switches the Library view", async () => {
    replies.library_saved_albums_list = [album, { ...album, browseId: "MPRE2", title: "Other" }];
    open("/library?tab=albums");
    fireEvent.change(await screen.findByRole("searchbox", { name: "Filter" }), { target: { value: "oth" } });
    expect(screen.queryByRole("link", { name: /Record/ })).toBeNull();
    fireEvent.click(screen.getByRole("button", { name: "Show as grid" }));
    expect(screen.getByRole("button", { name: "Show as list" })).toBeInTheDocument();
  });
});

describe("First run, pasted links, backup", () => {
  it("shows the welcome screen once", async () => {
    useSettings.setState({ welcomed: false });
    open("/");
    fireEvent.click(await button("Start listening"));
    expect(screen.queryByRole("dialog")).toBeNull();
    expect(called("settings_set").at(-1)).toMatchObject({ settings: { welcomed: true } });
  });

  it("opens a pasted page and plays a pasted video", async () => {
    replies.catalog_track = track("z");
    const router = open("/");
    await screen.findByRole("heading", { name: "Picks" });
    const paste = (text: string) => fireEvent.paste(document.body, { clipboardData: { getData: () => text } });
    paste("https://music.youtube.com/browse/MPRE1");
    await vi.waitFor(() => expect(router.state.location.pathname).toBe("/album/MPRE1"));
    paste("https://youtu.be/z");
    await vi.waitFor(() => expect(called("stream_resolve")).toEqual([{ videoId: "z", fresh: false }]));
    paste("https://example.com/x");
    expect(useUi.getState().toasts.at(-1)?.text).toBe("That link is not supported.");
  });

  it("backs up and reports where", async () => {
    replies.backup_export = "C:/Documents/Kumo/b.db";
    open("/settings/data");
    fireEvent.click(await button("Back up"));
    await vi.waitFor(() => expect(useUi.getState().toasts.at(-1)?.text).toBe("Backed up to C:/Documents/Kumo/b.db"));
  });
});

describe("Audio engine", () => {
  it("plays through the native engine once Settings choose it, and back", async () => {
    open("/settings/sound");
    const native = await screen.findByRole("radio", { name: "Native (default)" });
    expect(native).toBeChecked();
    act(() => useSettings.setState({ audioEngine: "webview" }));
    fireEvent.click(native);
    await vi.waitFor(() =>
      expect(called("settings_set").at(-1)).toMatchObject({ settings: { audioEngine: "native" } }),
    );
    invoke.mockClear();
    act(() => usePlayer.getState().playQueue([track("a")]));
    await vi.waitFor(() => expect(called("engine_load").at(-1)).toMatchObject({ url: "u" }));
    await vi.waitFor(() => expect(called("engine_play")).not.toHaveLength(0));
    fireEvent.click(screen.getByRole("radio", { name: "WebView2" }));
    await vi.waitFor(() => expect(called("engine_pause").length).toBeGreaterThan(0));
  });
});

describe("Phone remote", () => {
  const off = { enabled: false, devices: [] };
  const device = { id: "d1", name: "iPhone", lastSeen: 0, connected: true };
  const on = { enabled: true, url: "http://192.168.1.2:47860", devices: [device] };

  beforeEach(() => {
    Object.assign(replies, {
      remote_status: off,
      remote_set_enabled: on,
      remote_pair: { url: "http://192.168.1.2:47860/pair?code=x", qr: "<svg/>" },
      remote_revoke: { ...on, devices: [] },
      remote_release: null,
    });
    useRemoteOutput.setState({ name: null, clients: 0 });
  });

  it("is off until turned on, then pairs by QR code", async () => {
    open("/settings/devices");
    const toggle = await screen.findByRole("switch", { name: /control Kumo/ });
    // Disabled until Rust has said whether it is on.
    await vi.waitFor(() => expect(toggle).toBeEnabled());
    expect(toggle).not.toBeChecked();
    expect(screen.queryByRole("button", { name: "Pair a phone" })).not.toBeInTheDocument();
    fireEvent.click(toggle);
    fireEvent.click(await button("Pair a phone"));
    expect(called("remote_set_enabled")).toEqual([{ enabled: true }]);
    const qr = await screen.findByRole("img", { name: "Pairing QR code" });
    expect(qr.getAttribute("src")).toContain("data:image/svg+xml");
    expect(screen.getByText("http://192.168.1.2:47860/pair?code=x")).toBeInTheDocument();
  });

  it("lists paired devices and revokes one", async () => {
    replies.remote_status = on;
    open("/settings/devices");
    fireEvent.click(await button("Revoke iPhone"));
    expect(await screen.findByText("No device is paired.")).toBeInTheDocument();
    expect(called("remote_revoke")).toEqual([{ id: "d1" }]);
  });

  it("says when a phone has the sound and takes it back", async () => {
    open("/");
    useRemoteOutput.setState({ name: "iPhone" });
    expect(await screen.findByText("Playing on iPhone")).toBeInTheDocument();
    fireEvent.click(await button("Play on this computer"));
    expect(called("remote_release")).toHaveLength(1);
  });
});

describe("Jam", () => {
  beforeEach(() => {
    Object.assign(replies, {
      // A function, since the fake throws any reply that has a `code`.
      jam_host: () => ({ code: "KJ1-abc", link: "kumo://jam/KJ1-abc" }),
      jam_join: null,
      jam_leave: null,
      jam_permission: null,
    });
    useJam.setState({ role: null, invite: null, guests: [], host: null, connected: false });
  });

  it("hosts a room, sets what guests may do and ends it", async () => {
    open("/settings/devices");
    fireEvent.change(await screen.findByRole("textbox", { name: "Your name" }), { target: { value: "An" } });
    fireEvent.click(screen.getByRole("button", { name: "Start a room" }));
    expect(await screen.findByText("kumo://jam/KJ1-abc")).toBeInTheDocument();
    expect(called("jam_host")).toEqual([{ name: "An", permission: "add" }]);
    fireEvent.click(within(screen.getByRole("radiogroup", { name: "Guests may" })).getByRole("radio", { name: "Only listen" }));
    expect(called("jam_permission")).toEqual([{ permission: "listen" }]);
    fireEvent.click(screen.getByRole("button", { name: "End the room" }));
    expect(await button("Start a room")).toBeInTheDocument();
    expect(called("jam_leave")).toHaveLength(1);
  });

  it("joins by link and says why an invite is refused", async () => {
    open("/settings/devices");
    const box = await screen.findByRole("textbox", { name: "Invite code or link" });
    replies.jam_join = { code: "invalid_input", message: "Not a Jam invite" };
    fireEvent.change(box, { target: { value: "nope" } });
    fireEvent.click(screen.getByRole("button", { name: "Join" }));
    await vi.waitFor(() => expect(useUi.getState().toasts.at(-1)?.text).toContain("Not a Jam invite"));
    replies.jam_join = null;
    const again = screen.getByRole("textbox", { name: "Invite code or link" });
    expect(again).toHaveValue("nope");
    fireEvent.change(again, { target: { value: "kumo://jam/KJ1-abc" } });
    fireEvent.click(screen.getByRole("button", { name: "Join" }));
    expect(await button("Leave")).toBeInTheDocument();
    expect(called("jam_join").at(-1)).toEqual({ code: "kumo://jam/KJ1-abc", name: "" });
  });
});

describe("A Jam invite from outside", () => {
  beforeEach(() => {
    useJam.setState({ role: null, invite: null, guests: [], host: null, connected: false });
    replies.jam_join = null;
  });

  it("asks before joining by a link", async () => {
    open("/");
    replies.jam_take_invite = () => ({ code: "KJ1-abc", agreed: false });
    await act(() => takeInvite());
    expect(await screen.findByText(/You opened an invite link/)).toBeInTheDocument();
    expect(screen.getByRole("textbox", { name: "Invite code or link" })).toHaveValue("KJ1-abc");
    expect(called("jam_join")).toEqual([]);
    fireEvent.click(screen.getByRole("button", { name: "Join" }));
    expect(await button("Leave")).toBeInTheDocument();
    expect(called("jam_join")).toEqual([{ code: "KJ1-abc", name: "" }]);
  });

  it("joins at once from Discord, but never leaves a Jam for it", async () => {
    open("/");
    replies.jam_take_invite = () => ({ code: "KJ1-abc", agreed: true });
    await act(() => takeInvite());
    expect(called("jam_join")).toHaveLength(1);
    await act(() => takeInvite());
    expect(called("jam_join")).toHaveLength(1);
    expect(useUi.getState().toasts.at(-1)?.text).toMatch(/Leave it first/);
    replies.jam_take_invite = () => ({ code: null, agreed: false });
    await act(() => takeInvite());
    expect(useUi.getState().toasts.at(-1)?.text).toBe("This Jam invite is not valid.");
  });
});

describe("About this song", () => {
  const about = { description: "Written in a day.", url: "https://genius.com/x", related: [{ kind: "samples", title: "Old one", artists: ["Someone"] }], relatedFrom: "genius" };
  const openIt = async () => {
    const router = open("/playlist/PL1");
    fireEvent.keyDown(await screen.findByRole("button", { name: "Options for Song c" }), { key: "Enter" });
    expect(called("song_about")).toEqual([]);
    fireEvent.click(await screen.findByRole("menuitem", { name: "About this song" }));
    return router;
  };
  beforeEach(() => {
    useJam.setState({ role: null });
  });

  it("tells about it, and plays a song around it", async () => {
    Object.assign(replies, { song_about: about, song_named: track("old") });
    await openIt();
    expect(await screen.findByText("Written in a day.")).toBeInTheDocument();
    expect(screen.getByText(/Source: Genius\./)).toBeInTheDocument();
    fireEvent.click(within(screen.getByRole("region", { name: "Samples" })).getByRole("button", { name: /Old one/ }));
    await vi.waitFor(() => expect(usePlayer.getState().queue.items.map((x) => x.videoId)).toEqual(["old"]));
    expect(called("song_named")).toEqual([{ title: "Old one", artists: ["Someone"] }]);
    expect(screen.queryByRole("dialog")).toBeNull();
  });

  it("searches when the song is not surely there", async () => {
    Object.assign(replies, { song_about: about, song_named: null });
    const router = await openIt();
    fireEvent.click(await screen.findByRole("button", { name: /Old one/ }));
    await vi.waitFor(() => expect(router.state.location.pathname + router.state.location.search).toBe("/search?q=Old%20one%20Someone"));
  });

  it("tells nothing known from no answer", async () => {
    replies.song_about = { code: "network", message: "down" };
    await openIt();
    const retry = await screen.findByRole("button", { name: "Retry" });
    replies.song_about = { description: null, url: null, related: [], relatedFrom: null };
    fireEvent.click(retry);
    expect(await screen.findByText(/have nothing about this song/)).toBeInTheDocument();
  });
});

describe("Equalizer", () => {
  const settings = () => called("settings_set").at(-1) as { settings: Settings };
  beforeEach(() => useSettings.setState({ ...DEFAULT_SETTINGS, welcomed: true, language: "en" }));

  it("is not offered for the WebView2 engine", async () => {
    useSettings.setState({ audioEngine: "webview" });
    open("/settings/sound");
    expect(await screen.findByText(/WebView2 does not support it/)).toBeInTheDocument();
    expect(screen.getByRole("switch", { name: "Turn the Equalizer on" })).toBeDisabled();
    expect(called("engine_sound")).toEqual([]);
  });

  it("shapes the sound of the native engine and keeps the user's preset", async () => {
    useSettings.setState({ audioEngine: "native", language: "en" });
    open("/settings/sound");
    const band = await screen.findByRole("slider", { name: "1 kHz" });
    for (let i = 0; i < 5; i++) fireEvent.keyDown(band, { key: "ArrowUp" });
    expect(settings().settings.eqGains[5]).toBe(5);
    // Off: the engine stays flat.
    expect((called("engine_sound").at(-1) as { sound: { eq: number[] } }).sound.eq[5]).toBe(0);
    fireEvent.click(screen.getByRole("switch", { name: "Turn the Equalizer on" }));
    expect((called("engine_sound").at(-1) as { sound: { eq: number[] } }).sound.eq[5]).toBe(5);
    fireEvent.change(screen.getByRole("textbox", { name: "Preset name" }), { target: { value: "Mine" } });
    fireEvent.click(screen.getByRole("button", { name: "Save preset" }));
    expect(settings().settings.eqPresets).toEqual([{ name: "Mine", gains: [0, 0, 0, 0, 0, 5, 0, 0, 0, 0] }]);
    fireEvent.click(screen.getByRole("button", { name: "Bass boost" }));
    expect(settings().settings.eqGains[0]).toBe(6);
    fireEvent.click(screen.getByRole("button", { name: "Mine" }));
    expect(settings().settings.eqGains[5]).toBe(5);
    fireEvent.click(screen.getByRole("button", { name: "Delete this preset" }));
    expect(settings().settings.eqPresets).toEqual([]);
  });
});

describe("Playback speed", () => {
  it("is chosen in Settings and told to the engine that plays", async () => {
    useSettings.setState({ ...DEFAULT_SETTINGS, welcomed: true, language: "en", audioEngine: "native" });
    open("/settings/sound");
    fireEvent.change(await screen.findByRole("combobox", { name: "Playback speed" }), { target: { value: "150" } });
    expect(called("settings_set").at(-1)).toMatchObject({ settings: { playbackSpeed: 150 } });
    act(() => usePlayer.getState().playQueue([track("a")]));
    await vi.waitFor(() => expect(called("engine_speed").at(-1)).toEqual({ speed: 1.5 }));
    fireEvent.change(screen.getByRole("combobox", { name: "Playback speed" }), { target: { value: "100" } });
    await vi.waitFor(() => expect(called("engine_speed").at(-1)).toEqual({ speed: 1 }));
    act(() => usePlayer.setState({ queue: emptyQueue(), status: "idle" }));
    await act(() => updateSettings({ audioEngine: "webview" }));
  });
});

describe("AutoMix", () => {
  it("is turned on in Settings, for the native engine only", async () => {
    useSettings.setState({ ...DEFAULT_SETTINGS, welcomed: true, language: "en", audioEngine: "webview" });
    open("/settings/playback");
    const toggle = () => screen.getByRole("switch", { name: /AutoMix/ });
    await screen.findByRole("switch", { name: /AutoMix/ });
    expect(toggle()).toBeDisabled();
    await act(() => updateSettings({ audioEngine: "native" }));
    fireEvent.click(toggle());
    expect(called("settings_set").at(-1)).toMatchObject({ settings: { autoMix: true } });
    await act(() => updateSettings({ audioEngine: "webview", autoMix: false }));
  });
});

describe("Smart reorder", () => {
  const songs = [track("a"), track("b"), track("c"), track("d")];
  const tone = (videoId: string, bpm: number) => ({ videoId, bpm, key: 0 });
  const tones = [tone("a", 90), tone("b", 120), tone("c", 92), tone("d", 118)];
  const titles = () => {
    const { items, order } = usePlayer.getState().queue;
    return order.map((i) => items[i].videoId);
  };

  it("previews, applies and restores the order of the Queue after the current Track", async () => {
    replies.analysis_get = tones.filter((t) => t.videoId !== "c");
    replies.analysis_run = null;
    replies.analysis_stop = null;
    open("/library");
    act(() => usePlayer.getState().playQueue(songs));
    fireEvent.click(await button("Queue"));
    fireEvent.click(await button("Smart reorder"));
    const dialog = await screen.findByRole("dialog");
    const preview = await within(dialog).findByRole("list", { name: "New order" });
    const listed = () => within(preview).getAllByRole("listitem").map((li) => li.firstChild!.textContent);
    // From b: d is nearest; c has nothing known and stays at the end.
    expect(listed()).toEqual(["Song b", "Song d", "Song c"]);
    expect(within(dialog).getByText(/1 Track has no BPM/)).toBeInTheDocument();
    fireEvent.click(within(dialog).getByRole("button", { name: "Analyze now" }));
    expect(called("analysis_run")).toEqual([{ videoIds: ["c"] }]);
    fireEvent.click(within(dialog).getByRole("button", { name: "Stop" }));
    expect(called("analysis_stop")).toHaveLength(1);
    fireEvent.click(within(dialog).getByRole("button", { name: "Apply" }));
    expect(titles()).toEqual(["a", "b", "d", "c"]);
    fireEvent.click(await button("Restore the previous order"));
    expect(titles()).toEqual(["a", "b", "c", "d"]);
    act(() => useUi.setState({ queueOpen: false }));
  });

  it("reorders a Library playlist and can put it back", async () => {
    let stored = songs;
    replies.library_playlist_get = () => ({ playlist, tracks: stored });
    replies.library_playlist_reorder = (args: { videoIds: string[] }) => {
      stored = args.videoIds.map((id) => songs.find((s) => s.videoId === id)!);
      return null;
    };
    replies.analysis_get = tones;
    open("/library/playlist/p1");
    fireEvent.click(await button("Smart reorder"));
    fireEvent.click(await within(await screen.findByRole("dialog")).findByRole("button", { name: "Apply" }));
    await vi.waitFor(() =>
      expect(called("library_playlist_reorder")).toEqual([{ id: "p1", videoIds: ["a", "c", "d", "b"] }]),
    );
    fireEvent.click(await button("Restore the previous order"));
    await vi.waitFor(() =>
      expect(called("library_playlist_reorder").at(-1)).toEqual({ id: "p1", videoIds: ["a", "b", "c", "d"] }),
    );
  });
});

describe("Liked Songs", () => {
  const songs = [track("a"), track("b"), track("c")];

  it("can be Smart reordered", async () => {
    replies.library_liked_list = songs;
    replies.library_playlist_reorder = null;
    replies.analysis_get = [
      { videoId: "a", bpm: 90, key: 0 },
      { videoId: "b", bpm: 120, key: 0 },
      { videoId: "c", bpm: 92, key: 0 },
    ];
    open("/liked");
    await screen.findByText("Song a");
    fireEvent.click(await button("Smart reorder"));
    fireEvent.click(await within(await screen.findByRole("dialog")).findByRole("button", { name: "Apply" }));
    await vi.waitFor(() =>
      expect(called("library_playlist_reorder")).toEqual([{ id: "liked", videoIds: ["a", "c", "b"] }]),
    );
  });

  it("shows Smart shuffle suggestions without keeping them", async () => {
    replies.library_liked_list = songs;
    replies.radio_enhance = [track("x")];
    open("/liked");
    await screen.findByText("Song a");
    fireEvent.click(await button("Smart shuffle"));
    expect(await screen.findByText("Song x")).toBeInTheDocument();
    fireEvent.click(await button("Smart shuffle"));
    await vi.waitFor(() => expect(screen.queryByText("Song x")).toBeNull());
  });
});

describe("Sound output", () => {
  it("lists the devices for the native engine, remembers the choice and keeps a missing one", async () => {
    replies.output_devices = [{ id: "usb", name: "USB headset" }];
    useSettings.setState({ audioEngine: "native", outputDevice: "gone" });
    open("/settings/sound");
    const select = await screen.findByRole("combobox", { name: "Output device" });
    expect(await within(select).findByRole("option", { name: "USB headset" })).toBeInTheDocument();
    expect(select).toHaveDisplayValue("Chosen device (not connected, using the default)");
    fireEvent.change(select, { target: { value: "usb" } });
    expect(useSettings.getState().outputDevice).toBe("usb");
    fireEvent.click(screen.getByRole("switch", { name: /WASAPI exclusive/ }));
    await vi.waitFor(() =>
      expect(called("settings_set").at(-1)).toMatchObject({
        settings: { outputDevice: "usb", wasapiExclusive: true },
      }),
    );
  });

  it("says the WebView2 engine cannot choose a device", async () => {
    useSettings.setState({ audioEngine: "webview" });
    open("/settings/sound");
    expect(await screen.findByRole("combobox", { name: "Output device" })).toBeDisabled();
    expect(screen.getAllByText("Needs the native engine.").length).toBeGreaterThan(0);
    expect(called("output_devices")).toEqual([]);
  });
});

describe("Codec badge", () => {
  const playSongA = async () => {
    open("/album/MPRE1");
    fireEvent.click(await button("Play Song a"));
    await vi.waitFor(() => expect(called("stream_resolve")).toHaveLength(1));
  };

  it("names the codec and bitrate of the stream that is playing", async () => {
    replies.stream_resolve = { url: "u", mimeType: 'audio/webm; codecs="opus"', bitrate: 135_511 };
    await playSongA();
    expect(await screen.findByText("Opus 136 kbps")).toBeInTheDocument();
  });

  it("knows AAC, without a bitrate", async () => {
    replies.stream_resolve = { url: "u", mimeType: 'audio/mp4; codecs="mp4a.40.2"' };
    await playSongA();
    expect(await screen.findByText("AAC")).toBeInTheDocument();
  });

  it("is hidden when the source says nothing", async () => {
    await playSongA();
    expect(screen.queryByTestId("codec-badge")).not.toBeInTheDocument();
  });
});

describe("Headphones", () => {
  beforeEach(() => {
    replies.output_devices = [{ id: "usb", name: "USB headset" }];
    replies.headphones_list = { profiles: [{ id: 1, name: "HD 600" }], devices: {} };
    useSettings.setState({ audioEngine: "native" });
  });

  it("turns crossfeed on and gives a device a profile", async () => {
    open("/settings/sound");
    fireEvent.click(await screen.findByRole("switch", { name: "Headphone crossfeed" }));
    await vi.waitFor(() => expect(called("settings_set").at(-1)).toMatchObject({ settings: { crossfeed: true } }));
    fireEvent.change(await screen.findByRole("combobox", { name: "Profile for USB headset" }), {
      target: { value: "1" },
    });
    await vi.waitFor(() => expect(called("headphones_assign")).toEqual([{ deviceId: "usb", profileId: 1 }]));
  });

  it("imports a file, and says why a broken one is refused", async () => {
    replies.headphones_import = { code: "invalid_input", message: "Line 2: unreadable filter" };
    open("/settings/sound");
    const pick = async () =>
      fireEvent.change(await screen.findByLabelText("Import a profile"), {
        target: { files: [new File(["Preamp: -1 dB\nFilter: ?"], "My cans.txt")] },
      });
    await pick();
    expect(await screen.findByText(/Line 2: unreadable filter/)).toBeInTheDocument();
    expect(called("headphones_import")).toEqual([{ name: "My cans", source: "Preamp: -1 dB\nFilter: ?" }]);
    replies.headphones_import = 2;
    await pick();
    expect(await screen.findByText("Imported My cans")).toBeInTheDocument();
  });
});

describe("Visualizer", () => {
  const sent = () => called("engine_visualize").map((a) => (a as { on: boolean }).on);
  const openVisualizer = async () => {
    open("/");
    act(() => {
      usePlayer.setState({ queue: singleTrack, status: "playing" });
      useUi.setState({ nowPlaying: true });
    });
    fireEvent.click(await button("Visualizer"));
    return screen.findByRole("dialog", { name: "Visualizer" });
  };
  const singleTrack = { ...emptyQueue(), items: [track("a")], order: [0], position: 0 };
  const hide = (hidden: boolean) => {
    Object.defineProperty(document, "hidden", { configurable: true, value: hidden });
    act(() => void document.dispatchEvent(new Event("visibilitychange")));
  };

  beforeEach(() => {
    HTMLCanvasElement.prototype.getContext = (() => null) as never;
    useSettings.setState({ audioEngine: "native" });
    useRemoteOutput.setState({ name: null });
  });

  it("asks for the spectrum only while playing and on screen", async () => {
    const view = await openVisualizer();
    expect(sent()).toEqual([true]);
    act(() => usePlayer.setState({ status: "paused" }));
    expect(sent()).toEqual([true, false]);
    act(() => usePlayer.setState({ status: "playing" }));
    hide(true);
    hide(false);
    expect(sent()).toEqual([true, false, true, false, true]);
    fireEvent.click(within(view).getByRole("radio", { name: "Aurora" }));
    fireEvent.keyDown(window, { key: "Escape" });
    expect(sent().at(-1)).toBe(false);
    expect(screen.queryByRole("dialog", { name: "Visualizer" })).not.toBeInTheDocument();
    // Escape closed only the visualizer.
    expect(useUi.getState().nowPlaying).toBe(true);
  });

  it("lies behind the title bar and lends it the stage's colours", async () => {
    useSettings.setState({ theme: "light" });
    const wrapper = ({ children }: { children: React.ReactNode }) => <QueryClientProvider client={new QueryClient()}>{children}</QueryClientProvider>;
    const bar = render(<TitleBar />, { wrapper }).container.querySelector("header")!;
    const view = await openVisualizer();
    // Now Playing underneath must not show at the top of the window.
    expect(view).toHaveClass("inset-0");
    const night = view.style.getPropertyValue("--k-fg-primary");
    expect(night).not.toBe("");
    expect(bar.style.getPropertyValue("--k-fg-primary")).toBe(night);
    fireEvent.keyDown(window, { key: "Escape" });
    expect(bar.style.getPropertyValue("--k-fg-primary")).toBe("");
  });

  it("stays still for reduced motion", async () => {
    const usual = window.matchMedia;
    window.matchMedia = ((query: string) => ({ ...usual(query), matches: query.includes("reduced-motion") })) as never;
    await openVisualizer();
    expect(screen.getByText(/Motion is reduced/)).toBeInTheDocument();
    expect(sent()).toEqual([]);
    window.matchMedia = usual;
  });

  it("says the WebView2 engine cannot feed it", async () => {
    useSettings.setState({ audioEngine: "webview" });
    await openVisualizer();
    expect(screen.getByText(/needs the native engine/)).toBeInTheDocument();
    expect(sent()).toEqual([]);
  });
});

describe("Song preview", () => {
  const play = vi.spyOn(HTMLMediaElement.prototype, "play");
  const hold = async (target: Element, ms = 400) => {
    fireEvent.pointerDown(target, { button: 0 });
    await act(() => new Promise((r) => setTimeout(r, ms)));
  };
  beforeEach(() => {
    play.mockResolvedValue(undefined);
    useJam.setState({ role: null });
  });

  it("plays while a card is held, and letting go neither plays nor opens it", async () => {
    const router = open("/");
    const card = await screen.findByRole("link", { name: /Record/ });
    await hold(card);
    expect(await screen.findByText("Previewing Song a")).toBeInTheDocument();
    fireEvent.pointerUp(card);
    fireEvent.click(card);
    expect(screen.queryByText("Previewing Song a")).toBeNull();
    expect(router.state.location.pathname).toBe("/");
    expect(usePlayer.getState().queue.order).toHaveLength(0);
    expect(called("history_record")).toEqual([]);
    await act(() => new Promise((r) => setTimeout(r)));
    fireEvent.click(card);
    await vi.waitFor(() => expect(router.state.location.pathname).toBe("/album/MPRE1"));
  });

  it("plays an Artist's top song, and Escape stops it", async () => {
    open("/");
    await hold(await screen.findByRole("link", { name: /^Artist/ }));
    expect(await screen.findByText("Previewing Song a")).toBeInTheDocument();
    fireEvent.keyDown(window, { key: "Escape" });
    expect(screen.queryByText("Previewing Song a")).toBeNull();
  });

  it("is on the menu and the P key, and holding can be turned off", async () => {
    useSettings.setState({ songPreview: "menu" });
    open("/playlist/PL1");
    const row = await screen.findByTestId("track-row");
    await hold(row);
    expect(screen.queryByText("Previewing Song c")).toBeNull();
    fireEvent.pointerEnter(row);
    fireEvent.keyDown(window, { key: "p" });
    expect(await screen.findByText("Previewing Song c")).toBeInTheDocument();
    fireEvent.keyDown(window, { key: "p" });
    expect(screen.queryByText("Previewing Song c")).toBeNull();
    await openMenu("Options for Song c");
    fireEvent.click(await screen.findByRole("menuitem", { name: "Preview" }));
    expect(await screen.findByText("Previewing Song c")).toBeInTheDocument();
    act(() => void fireEvent.blur(window));
    expect(screen.queryByText("Previewing Song c")).toBeNull();
  });
});
