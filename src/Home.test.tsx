/** Home's suggestions: both sources, what Kumo works out itself, and the menu in the title bar. */
import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { act, cleanup, fireEvent, render, screen, within } from "@testing-library/react";
import { createHashRouter, RouterProvider } from "react-router";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { Providers, routes } from "./App";
import { TitleBar } from "./components/TitleBar";
import { DEFAULT_SETTINGS } from "./lib/api";
import { useBlocks } from "./lib/blocks";
import i18n from "./lib/i18n";
import { emptyQueue } from "./lib/queue";
import { usePlayer } from "./player/store";
import { useSettings } from "./stores/settings";
import { useUi } from "./stores/ui";

const invoke = vi.hoisted(() => vi.fn());
vi.mock("@tauri-apps/api/core", () => ({ invoke, isTauri: () => false, convertFileSrc: (p: string) => p }));
vi.mock("@tauri-apps/api/event", () => ({ listen: async () => () => {} }));

const track = (id: string, more = {}) => ({ videoId: id, title: `Song ${id}`, artists: ["Ana"], durationSec: 185, ...more });
const shelf = (title: string, ...items: unknown[]) => ({ title, items });
const artist = (id: string, name: string) => ({ type: "artist", channelId: id, name });
const list = (id: string, title: string) => ({ type: "playlist", playlistId: id, title });
const idle = { running: false, syncedAt: null, error: null, skipped: [] };
const out = { supported: true, signedIn: false, name: "", sync: idle };
const signedIn = { supported: true, signedIn: true, name: "Bo", sync: idle };
const MIX = "spotify:playlist:mix";

let replies: Record<string, unknown>;

beforeEach(async () => {
  replies = {
    catalog_home: ({ language }: { language: string }) => [
      shelf(language === "vi" ? "Thịnh hành" : "Trending", list("PL1", "Viral")),
      shelf("Mixes", list("PL2", "Focus")),
    ],
    spotify_home: [{ id: "spotify:section:1", ...shelf("Made for Bo", list(MIX, "Daily Mix 1")) }],
    region: "VN",
    spotify_status: out,
    library_liked_list: [],
    library_playlists_list: [],
    library_saved_albums_list: [],
    library_followed_artists_list: [],
    history_private_get: false,
    settings_set: null,
    stream_resolve: { url: "u", mimeType: "audio/webm" },
  };
  invoke.mockReset().mockImplementation(async (command: string, args?: unknown) => {
    const value = replies[command];
    if ((value as { code?: string } | null)?.code) throw value;
    return typeof value === "function" ? value(args) : (value ?? null);
  });
  usePlayer.setState({ queue: emptyQueue(), status: "idle", error: null, stream: null });
  useUi.setState({ toasts: [], nowPlaying: false, palette: false, mini: null, queueOpen: false });
  useBlocks.setState({ blocks: [] });
  useSettings.setState({ ...DEFAULT_SETTINGS, language: "en", welcomed: true });
  await i18n.changeLanguage("en");
});
afterEach(cleanup);

let router: ReturnType<typeof createHashRouter>;
/** The whole window, title bar too, at an address as in the app. */
function open(path = "/") {
  window.location.hash = `#${path}`;
  router = createHashRouter(routes);
  render(
    <QueryClientProvider client={new QueryClient({ defaultOptions: { queries: { retry: false } } })}>
      <Providers>
        <TitleBar />
        <RouterProvider router={router} />
      </Providers>
    </QueryClientProvider>,
  );
}
const go = (path: string) => act(() => router.navigate(path));
const called = (command: string) => invoke.mock.calls.filter(([c]) => c === command).map(([, args]) => args);
const refuse = (code: string) => ({ code, message: "" });
const heading = (name: string) => screen.findByRole("heading", { name });
const region = async (name: string) => within(await screen.findByRole("region", { name }));
const label = () => screen.getByRole("button", { name: /^Suggestions on Home/ });
async function openMenu() {
  act(() => label().focus());
  fireEvent.keyDown(label(), { key: "Enter" });
  return within(await screen.findByRole("menu"));
}
const headings = () => screen.getAllByRole("heading", { level: 2 }).map((h) => h.textContent);

describe("Home from YouTube Music", () => {
  it("is asked for in the language of the interface, and again when that changes", async () => {
    open();
    await heading("Trending");
    await act(async () => {
      useSettings.setState({ language: "vi" });
      await i18n.changeLanguage("vi");
    });
    await heading("Thịnh hành");
    expect(screen.queryByRole("heading", { name: "Trending" })).toBeNull();
    expect(called("catalog_home")).toEqual([
      { language: "en", country: "VN" },
      { language: "vi", country: "VN" },
    ]);
    expect(called("spotify_home")).toEqual([]);
  });

  it("keeps the place of the Library's shelves in either language", async () => {
    replies.library_followed_artists_list = [{ channelId: "UC1", name: "Ana" }];
    // As saved before these shelves had keys of their own.
    useSettings.setState({ home: { hidden: [], order: ["Trending", "Nghệ sĩ đang theo dõi", "Mixes"], pins: [] } });
    open();
    await heading("Artists you follow");
    await vi.waitFor(() => expect(headings()).toEqual(["Trending", "Artists you follow", "Mixes"]));
  });

  it("leaves out what is blocked", async () => {
    useBlocks.setState({ blocks: [{ kind: "artist", id: "UCx", name: "Loud", until: null }] });
    replies.catalog_home = [
      shelf("Charts", artist("UC1", "Ana"), artist("UCx", "Loud")),
      shelf("Only loud", { type: "track", ...track("l", { artists: ["Loud"], artistId: "UCx" }) }),
    ];
    open();
    await screen.findByRole("link", { name: /Ana/ });
    expect(screen.queryByRole("link", { name: /Loud/ })).toBeNull();
    expect(screen.queryByText("Song l")).toBeNull();
  });
});

describe("Music where the user lives", () => {
  const chart = (country: string) => list(`PL-${country}`, `Top of ${country}`);
  const brazil = [
    { id: "s:1", ...shelf("Made for Bo", list(MIX, "Daily Mix 1")) },
    { id: "s:2", regional: true, ...shelf("Charts", { ...list("spotify:playlist:br", "50 bài hát hàng đầu tại Brazil"), author: "Spotify" }) },
    { id: "s:3", regional: true, ...shelf("Bom dia", list("spotify:playlist:funk", "Funk Hits")) },
  ];
  beforeEach(() => {
    replies.catalog_country = ({ country }: { country: string }) => [chart(country)];
  });

  it("puts the country's charts and those of music in English in place of the account's country", async () => {
    replies.spotify_status = signedIn;
    replies.spotify_home = brazil;
    open();
    await heading("Popular in Vietnam");
    await heading("Popular in United Kingdom");
    expect(headings()).toEqual(["Made for Bo", "Popular in Vietnam", "Popular in United States", "Popular in United Kingdom"]);
    // At another hour Spotify shows no chart to tell the country by.
    expect(called("settings_set").at(-1).settings.spotifyCountry).toBe("BR");
    cleanup();
    replies.spotify_home = [brazil[0], brazil[2]];
    open();
    await heading("Made for Bo");
    expect(screen.queryByRole("heading", { name: "Bom dia" })).toBeNull();
  });

  it("keeps what Spotify shows to everybody when the account is from the same country", async () => {
    replies.spotify_status = signedIn;
    replies.spotify_home = brazil;
    useSettings.setState({ country: "BR" });
    open();
    await heading("Bom dia");
    await heading("Popular in Brazil");
    expect(screen.getByRole("heading", { name: "Charts" })).toBeInTheDocument();
  });

  it("adds only music in English to YouTube Music, whose own charts are the country's", async () => {
    open();
    await heading("Popular in United States");
    await heading("Popular in United Kingdom");
    expect(screen.queryByRole("heading", { name: "Popular in Vietnam" })).toBeNull();
    expect(called("catalog_country").map((args) => args.country)).toEqual(["US", "GB"]);
  });

  it("changes the country where Home is arranged, and turns a country off", async () => {
    replies.spotify_status = signedIn;
    replies.spotify_home = brazil;
    open("/home");
    fireEvent.click(await screen.findByRole("switch", { name: "Popular in United Kingdom" }));
    fireEvent.change(screen.getByRole("combobox", { name: "Country of the popular lists" }), { target: { value: "JP" } });
    await screen.findByRole("switch", { name: "Popular in Japan" });
    await go("/");
    await heading("Popular in Japan");
    for (const name of ["Popular in Vietnam", "Popular in United Kingdom"]) expect(screen.queryByRole("heading", { name })).toBeNull();
  });
});

describe("What Kumo works out itself", () => {
  const heard = (id: string, more = {}) => ({ track: track(id, more), startedAt: 1, listenedSec: 100 });

  it("offers the Smart lists, but for the one of this hour", async () => {
    replies.smart_lists_list = {
      lists: [
        { id: "daylist", part: "morning", tracks: [track("d")] },
        { id: "dailyMix", part: null, tracks: [track("a"), track("b")] },
      ],
      discovery: false,
    };
    open();
    const row = await region("Made for you");
    expect(row.getAllByRole("link").map((a) => a.getAttribute("href"))).toEqual(["#/smart-lists", "#/smart-lists/dailyMix"]);
    fireEvent.click(row.getByRole("button", { name: "Play Daily mix" }));
    expect(usePlayer.getState().queue.items.map((x) => x.videoId)).toEqual(["a", "b"]);
  });

  it("lists the Albums and Artists heard last once each, and no spoken words", async () => {
    replies.history_page = [
      heard("a", { album: { title: "Tides", browseId: "MPRE1" } }),
      heard("b", { artistId: "UC1" }),
      heard("c", { album: { title: "Tides", browseId: "MPRE1" } }),
      heard("pod:1", { album: { title: "Talk", browseId: "pod:show-1" } }),
      heard("radio:1"),
    ];
    open();
    const row = await region("Recently played");
    expect(row.getAllByRole("link").map((a) => a.getAttribute("href"))).toEqual(["#/history", "#/album/MPRE1", "#/artist/UC1"]);
    expect(screen.queryByRole("region", { name: "Keep listening" })).toBeNull();
  });

  it("shows nothing of its own before anything was heard", async () => {
    open();
    await heading("Trending");
    for (const name of ["Made for you", "Recently played"]) expect(screen.queryByRole("region", { name })).toBeNull();
    expect(called("catalog_similar")).toEqual([]);
  });

  it("suggests Artists like the one heard most who is not blocked, and asks nothing while that is off", async () => {
    replies.stats_get = {
      artists: [
        { name: "Loud", id: "UCx", plays: 9 },
        { name: "Nameless", plays: 8 },
        { name: "Ana", id: "UC1", plays: 7 },
      ],
    };
    replies.catalog_similar = [{ channelId: "UC2", name: "Cy" }, { channelId: "UCx", name: "Loud" }];
    useBlocks.setState({ blocks: [{ kind: "artist", id: "UCx", name: "Loud", until: null }] });
    useSettings.setState({ home: { hidden: ["kumo:similar"], order: [], pins: [] } });
    open("/home");
    const off = await screen.findByRole("switch", { name: "Artists like Ana" });
    expect(off).not.toBeChecked();
    expect(called("catalog_similar")).toEqual([]);
    fireEvent.click(off);
    await go("/");
    const row = await region("Artists like Ana");
    expect(row.getAllByRole("link").map((a) => a.textContent)).toEqual([expect.stringContaining("Cy")]);
    expect(called("catalog_similar")).toEqual([{ channelId: "UC1" }]);
  });

  it("loses only that shelf when it cannot be asked for", async () => {
    replies.stats_get = { artists: [{ name: "Ana", id: "UC1", plays: 7 }] };
    replies.catalog_similar = refuse("network");
    open();
    await heading("Trending");
    await vi.waitFor(() => expect(called("catalog_similar").length).toBeGreaterThan(0));
    expect(screen.queryByRole("heading", { name: "Artists like Ana" })).toBeNull();
    expect(screen.queryByRole("alert")).toBeNull();
  });
});

describe("The menu in the title bar", () => {
  it("signs in to Spotify, and Home follows it", async () => {
    replies.spotify_sign_in = signedIn;
    open();
    await heading("Trending");
    expect(label()).toHaveAccessibleName("Suggestions on Home · YouTube Music");
    const menu = await openMenu();
    expect(menu.queryByRole("menuitemradio", { name: "Spotify" })).toBeNull();
    replies.spotify_status = signedIn;
    fireEvent.click(menu.getByRole("menuitem", { name: "Sign in to Spotify" }));
    await heading("Made for Bo");
    expect(screen.queryByRole("heading", { name: "Trending" })).toBeNull();
    expect(label()).toHaveAccessibleName("Suggestions on Home · Spotify · Bo");
    expect(called("spotify_home")).toEqual([{ language: "en", timeZone: Intl.DateTimeFormat().resolvedOptions().timeZone }]);
  });

  it("changes the source without touching the music, and remembers it and each one's order", async () => {
    replies.spotify_status = signedIn;
    useSettings.setState({ home: { hidden: ["spotify:section:2"], order: ["Mixes", "Trending"], pins: [] } });
    replies.spotify_home = [
      { id: "spotify:section:1", ...shelf("Good morning", list(MIX, "Daily Mix 1")) },
      { id: "spotify:section:2", ...shelf("Not this", list("spotify:playlist:2", "No")) },
    ];
    act(() => usePlayer.getState().playQueue([track("a")] as never));
    open();
    await heading("Good morning");
    expect(screen.queryByRole("heading", { name: "Not this" })).toBeNull();
    let menu = await openMenu();
    expect(menu.getByRole("menuitemradio", { name: "Spotify" })).toBeChecked();
    fireEvent.click(menu.getByRole("menuitemradio", { name: "YouTube Music" }));
    await heading("Trending");
    expect(headings().filter((h) => h !== "Song a")).toEqual(["Mixes", "Trending"]);
    expect(called("settings_set").at(-1).settings.homeSource).toBe("youtube");
    expect(usePlayer.getState().queue.items).toHaveLength(1);
    menu = await openMenu();
    fireEvent.click(menu.getByRole("menuitemradio", { name: "Spotify" }));
    await heading("Good morning");
    expect(screen.queryByRole("heading", { name: "Trending" })).toBeNull();
  });

  it("says when the session ended, and Home goes to YouTube Music but keeps the choice", async () => {
    useSettings.setState({ homeSource: "spotify" });
    replies.spotify_status = signedIn;
    replies.spotify_home = () => {
      replies.spotify_status = { ...out, sync: { ...idle, error: "signed_out" } };
      throw refuse("signed_out");
    };
    open();
    await heading("Trending", );
    expect(label()).toHaveAccessibleName("Suggestions on Home · YouTube Music · Spotify session ended");
    expect(useSettings.getState().homeSource).toBe("spotify");
    const menu = await openMenu();
    expect(menu.getByText("Spotify did not take this session. Sign in again.")).toBeInTheDocument();
    expect(menu.getByRole("menuitem", { name: "Sign in to Spotify" })).toBeInTheDocument();
  });

  it("offers to try again or change the source when Spotify cannot be reached", async () => {
    replies.spotify_status = { ...signedIn, sync: { ...idle, error: "network" } };
    replies.spotify_home = refuse("network");
    open();
    const alert = within(await screen.findByRole("alert", {}, { timeout: 4000 }));
    expect(label()).toHaveAccessibleName("Suggestions on Home · Spotify · Spotify is offline");
    expect(alert.getByRole("button", { name: "Retry" })).toBeInTheDocument();
    fireEvent.click(alert.getByRole("button", { name: "Use YouTube Music" }));
    await heading("Trending");
  });

  it("shows how the sync is doing and starts it", async () => {
    replies.spotify_status = { ...signedIn, sync: { ...idle, syncedAt: 1 } };
    replies.spotify_sync = { ...signedIn, sync: { ...idle, running: true } };
    open();
    await heading("Made for Bo");
    const menu = await openMenu();
    expect(menu.getByText("Connected as Bo")).toBeInTheDocument();
    expect(menu.getByText(/^Synced at/)).toBeInTheDocument();
    replies.spotify_status = replies.spotify_sync;
    fireEvent.click(menu.getByRole("menuitem", { name: "Sync now" }));
    await vi.waitFor(() => expect(label()).toHaveAccessibleName("Suggestions on Home · Spotify · syncing Spotify"));
  });

  it("says why Spotify is not there, and leads to the accounts and the Private session by keyboard", async () => {
    replies.spotify_status = { ...out, supported: false };
    replies.history_private_set = ({ on }: { on: boolean }) => void (replies.history_private_get = on);
    open();
    await heading("Trending");
    let menu = await openMenu();
    const signIn = menu.getByRole("menuitem", { name: /Sign in to Spotify.*Signing in needs Windows/ });
    expect(signIn).toHaveAttribute("aria-disabled", "true");
    fireEvent.keyDown(document.activeElement!, { key: "Escape" });
    await vi.waitFor(() => expect(label()).toHaveFocus());

    menu = await openMenu();
    fireEvent.click(menu.getByRole("menuitemcheckbox", { name: "Private session" }));
    await vi.waitFor(() => expect(called("history_private_set")).toEqual([{ on: true }]));
    menu = await openMenu();
    fireEvent.click(menu.getByRole("menuitem", { name: "Manage accounts" }));
    await vi.waitFor(() => expect(router.state.location.pathname).toBe("/settings/accounts"));
  });
});

describe("A playlist of Spotify", () => {
  const songs = [track("spotify:track:1"), track("spotify:track:2")];
  const page = { libraryId: null, playlist: { playlistId: MIX, title: "Daily Mix 1", author: "Spotify" }, tracks: songs };

  beforeEach(() => {
    replies.spotify_status = signedIn;
    replies.spotify_playlist = page;
    replies.spotify_find = ({ id }: { id: string }) => track(`yt-${id.at(-1)}`);
  });

  it("plays from its card, looking for a song only when its turn comes", async () => {
    open();
    fireEvent.click(await screen.findByRole("button", { name: "Play Daily Mix 1" }));
    await vi.waitFor(() => expect(called("stream_resolve")).toEqual([{ videoId: "yt-1", fresh: false }]));
    expect(called("spotify_playlist")).toEqual([{ id: MIX }]);
    expect(called("spotify_find")[0]).toEqual({ id: "spotify:track:1" });
  });

  it("opens, plays and is saved as it is now", async () => {
    replies.smart_lists_save = { id: "p9", name: "Daily Mix 1" };
    replies.spotify_found = { "spotify:track:2": track("yt-2", { title: "Found" }) };
    open(`/playlist/${MIX}`);
    await heading("Daily Mix 1");
    // The song found before goes by the id it plays with.
    await screen.findByText("Found");
    expect(called("spotify_find")).toEqual([]);
    expect(called("catalog_playlist")).toEqual([]);
    fireEvent.click(screen.getByRole("button", { name: "Save to Library" }));
    await screen.findByText("Saved Daily Mix 1");
    expect(called("smart_lists_save")).toEqual([{ name: "Daily Mix 1", tracks: songs }]);
    fireEvent.click(screen.getByRole("button", { name: "Play Found" }));
    await vi.waitFor(() => expect(called("stream_resolve")).toEqual([{ videoId: "yt-2", fresh: false }]));
  });

  it("opens the Library's copy where there is one", async () => {
    replies.spotify_playlist = { ...page, libraryId: "p1" };
    replies.library_playlist_get = { playlist: { id: "p1", name: "Mine", isLiked: false, trackCount: 0 }, tracks: [] };
    open(`/playlist/${MIX}`);
    await heading("Mine");
    expect(router.state.location.pathname).toBe("/library/playlist/p1");
  });

  it("says when it is closed, and asks to sign in again when the session ended", async () => {
    replies.spotify_playlist = refuse("not_found");
    open(`/playlist/${MIX}`);
    const closed = await screen.findByRole("alert", {}, { timeout: 4000 });
    expect(closed).toHaveTextContent("This playlist is gone, or Spotify does not let it be seen.");
    cleanup();
    replies.spotify_playlist = refuse("signed_out");
    open(`/playlist/${MIX}`);
    const ended = within(await screen.findByRole("alert", {}, { timeout: 4000 }));
    expect(ended.getByRole("link", { name: "Sign in to Spotify" })).toHaveAttribute("href", "#/settings/accounts");
  });
});

describe("The page of an ordinary channel", () => {
  it("has its videos and playlists, plays them and shows no length it does not know", async () => {
    const channel = { channelId: "UC9", name: "Lofi Music", thumbnailUrl: "https://yt3.googleusercontent.com/x" };
    replies.catalog_artist = {
      artist: channel,
      topSongs: [],
      albums: [],
      singles: [],
      videos: [track("v1", { durationSec: 0 }), track("v2", { durationSec: 0 })],
      playlists: [{ playlistId: "PL9", title: "Rain" }],
    };
    replies.library_followed_artist_toggle = true;
    open("/artist/UC9");
    await heading("Lofi Music");
    const videos = await region("Videos");
    expect(videos.queryByText("0:00")).toBeNull();
    fireEvent.click(videos.getByRole("button", { name: /Song v2.*Ana/ }));
    await vi.waitFor(() => expect(called("stream_resolve")).toEqual([{ videoId: "v2", fresh: false }]));
    expect((await region("Playlists")).getByRole("link", { name: /Rain/ })).toHaveAttribute("href", "#/playlist/PL9");
    fireEvent.click(screen.getByRole("button", { name: "Play all" }));
    expect(usePlayer.getState().queue.items.map((x) => x.videoId)).toEqual(["v1", "v2"]);
    fireEvent.click(screen.getByRole("button", { name: "Follow" }));
    await vi.waitFor(() => expect(called("library_followed_artist_toggle")).toEqual([{ artist: channel }]));
  });
});
