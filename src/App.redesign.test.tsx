/** What M5 brought: ways back, recent searches, the listening history, Home's order, own Themes, other audio. */
import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { act, cleanup, fireEvent, render, screen, within } from "@testing-library/react";
import { createMemoryRouter, RouterProvider } from "react-router";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { Providers, routes } from "./App";
import { DEFAULT_SETTINGS } from "./lib/api";
import { emptyQueue } from "./lib/queue";
import { useRadios } from "./lib/radios";
import i18n from "./lib/i18n";
import { usePlayer } from "./player/store";
import { useSettings } from "./stores/settings";
import { useUi } from "./stores/ui";

const invoke = vi.hoisted(() => vi.fn());
vi.mock("@tauri-apps/api/core", () => ({ invoke, isTauri: () => false, convertFileSrc: (p: string) => p }));
vi.mock("@tauri-apps/api/event", () => ({ listen: async () => () => {} }));

const track = (id: string) => ({ videoId: id, title: `Song ${id}`, artists: ["Artist"], durationSec: 185 });
const album = { browseId: "MPRE1", title: "Record", artists: ["Artist"], kind: "album" };
const mix = { id: "p1", name: "Mix", isLiked: false, trackCount: 3 };

let replies: Record<string, unknown>;

beforeEach(async () => {
  localStorage.clear();
  useRadios.setState([], true);
  replies = {
    catalog_home: [{ title: "Picks", items: [{ type: "album", ...album }, { type: "track", ...track("a") }] }],
    catalog_album: { album, tracks: ["a", "b", "c"].map(track) },
    library_liked_list: [],
    library_playlists_list: [{ id: "liked", name: "Liked Songs", isLiked: true, trackCount: 0 }, mix],
    library_saved_albums_list: [],
    library_followed_artists_list: [],
    stream_resolve: { url: "u", mimeType: "audio/webm" },
  };
  invoke.mockReset().mockImplementation(async (command: string, args?: unknown) => {
    const value = replies[command];
    if ((value as { code?: string } | null)?.code) throw value;
    return typeof value === "function" ? value(args) : value;
  });
  usePlayer.setState({ queue: emptyQueue(), status: "idle", error: null, stream: null });
  useUi.setState({ toasts: [], nowPlaying: false, palette: false, mini: null, queueOpen: false, sourceTrack: null });
  useSettings.setState({ ...DEFAULT_SETTINGS, language: "en", welcomed: true });
  await i18n.changeLanguage("en");
});

afterEach(() => {
  cleanup();
  vi.useRealTimers();
});

function open(path: string) {
  const router = createMemoryRouter(routes, { initialEntries: [path] });
  render(
    <QueryClientProvider client={new QueryClient({ defaultOptions: { queries: { retry: false } } })}>
      <Providers>
        <RouterProvider router={router} />
      </Providers>
    </QueryClientProvider>,
  );
  return router;
}

const called = (command: string) => invoke.mock.calls.filter(([c]) => c === command).map(([, args]) => args);
const button = (name: string | RegExp) => screen.findByRole("button", { name });
const undo = async () => fireEvent.click(await button("Undo"));

describe("Undo", () => {
  it("puts a Track taken out of a Library playlist back in its place", async () => {
    let ids = ["a", "b", "c"];
    replies.library_playlist_get = () => ({ playlist: mix, tracks: ids.map(track) });
    replies.library_playlist_remove_track = ({ videoId }: { videoId: string }) => void (ids = ids.filter((x) => x !== videoId));
    replies.library_playlist_add_track = ({ track: added }: { track: { videoId: string } }) => {
      ids = [...ids, added.videoId];
      return true;
    };
    replies.library_playlist_reorder = ({ videoIds }: { videoIds: string[] }) => void (ids = videoIds);
    open("/library/playlist/p1");
    await screen.findByText("Song b");
    fireEvent.click(screen.getAllByRole("button", { name: "Remove from playlist" })[1]);
    expect(await screen.findByText("Removed Song b from Mix")).toBeInTheDocument();
    expect(ids).toEqual(["a", "c"]);
    await undo();
    await vi.waitFor(() => expect(ids).toEqual(["a", "b", "c"]));
    expect(await screen.findByText("Song b")).toBeInTheDocument();
  });

  it("takes back an addition, and a removal from the Queue", async () => {
    replies.library_playlist_add_track = true;
    open("/album/MPRE1");
    fireEvent.keyDown(await button("Options for Song a"), { key: "Enter" });
    fireEvent.click(await screen.findByRole("menuitem", { name: "Add to Library playlist" }));
    fireEvent.click(await within(await screen.findByRole("dialog")).findByRole("button", { name: "Mix" }));
    await undo();
    await vi.waitFor(() => expect(called("library_playlist_remove_track")).toEqual([{ id: "p1", videoId: "a" }]));

    act(() => usePlayer.getState().playQueue(["a", "b", "c"].map(track)));
    act(() => useUi.setState({ queueOpen: true }));
    fireEvent.click(await button("Remove Song b from the Queue"));
    const queued = () => usePlayer.getState().queue.order.map((i) => usePlayer.getState().queue.items[i].videoId);
    expect(queued()).toEqual(["a", "c"]);
    await undo();
    expect(queued()).toEqual(["a", "b", "c"]);
  });
});

describe("Recent searches", () => {
  it("are kept once a search has settled, offered again and forgotten", async () => {
    let kept = ["old one"];
    replies.searches_list = () => kept;
    replies.searches_add = ({ query }: { query: string }) => void (kept = [query, ...kept]);
    replies.searches_forget = ({ query }: { query: string | null }) => void (kept = query ? kept.filter((x) => x !== query) : []);
    replies.catalog_search = { songs: [track("s")], albums: [], artists: [], playlists: [] };
    const router = open("/search");
    const recent = within(await screen.findByRole("region", { name: "Recent searches" }));
    fireEvent.change(screen.getByRole("searchbox"), { target: { value: "oas" } });
    await screen.findByText("Song s");
    fireEvent.change(screen.getByRole("searchbox"), { target: { value: "oasis" } });
    await vi.waitFor(() => expect(called("searches_add")).toEqual([{ query: "oasis" }]), { timeout: 4000 });
    expect(recent).toBeTruthy();
    await act(() => router.navigate("/search"));
    fireEvent.click(await button("Remove “old one” from recent searches"));
    await vi.waitFor(() => expect(screen.queryByText("old one")).toBeNull());
    fireEvent.click(await button("oasis"));
    expect(router.state.location.search).toBe("?q=oasis");
  });
});

describe("The listening history", () => {
  const at = (day: number, hour: number) => new Date(2026, 2, day, hour).getTime();
  const heard = (id: string, startedAt: number) => ({ track: track(id), startedAt, listenedSec: 185 });

  it("is listed by day, filtered in Rust, and played from any listen", async () => {
    replies.history_page = [heard("c", at(5, 9)), heard("b", at(4, 22)), heard("a", at(4, 21))];
    open("/history");
    expect(await screen.findByRole("heading", { name: /March 5, 2026/ })).toBeInTheDocument();
    expect(screen.getByRole("heading", { name: /March 4, 2026/ })).toBeInTheDocument();
    fireEvent.click(await button("Play Song a"));
    // The rest of that day comes along.
    expect(usePlayer.getState().queue.items.map((x) => x.videoId)).toEqual(["b", "a"]);
    expect(usePlayer.getState().queue.position).toBe(1);

    replies.history_page = [];
    fireEvent.change(screen.getByRole("searchbox", { name: "Filter the history" }), { target: { value: "x" } });
    fireEvent.change(screen.getByRole("combobox", { name: "Source" }), { target: { value: "local" } });
    expect(await screen.findByText("No listen matches the filter.")).toBeInTheDocument();
    expect(called("history_page").at(-1)).toEqual({ asked: { before: null, query: "x", source: "local" } });
  });

  it("asks for the next page after the last listen it has", async () => {
    const all = Array.from({ length: 100 }, (_, i) => heard(`t${i}`, at(5, 9) - i * 1000));
    replies.history_page = ({ asked }: { asked: { before: [number, string] | null } }) => (asked.before ? [heard("last", at(1, 1))] : all);
    // jsdom lays nothing out, and only the rows in view are drawn.
    const height = vi.spyOn(Element.prototype, "clientHeight", "get").mockReturnValue(600);
    open("/history");
    await screen.findByText("Song t0");
    expect(called("history_page")).toHaveLength(1);
    fireEvent.scroll(document.querySelector("[data-scroll]")!, { target: { scrollTop: 100 * 60 } });
    await vi.waitFor(() =>
      expect(called("history_page").at(-1)).toEqual({ asked: { before: [at(5, 9) - 99_000, "t99"], query: "", source: null } }),
    );
    height.mockRestore();
  });
});

describe("Home", () => {
  it("sends no Artist's name out until releases to come are turned on", async () => {
    replies.library_followed_artists_list = [{ channelId: "UC1", name: "Ana" }];
    replies.upcoming_releases = [{ artist: "Ana", title: "Soon", date: "2999-01-01" }];
    const router = open("/");
    await screen.findByRole("heading", { name: "Picks" });
    expect(called("upcoming_releases")).toEqual([]);
    await act(() => router.navigate("/home"));
    fireEvent.click(await screen.findByRole("switch", { name: /Upcoming|Coming/i }));
    expect(called("upcoming_releases")).toEqual([]);
    await act(() => router.navigate("/"));
    expect(await screen.findByText("Soon")).toBeInTheDocument();
    expect(called("upcoming_releases")).toEqual([{ artist: "Ana" }]);
  });

  it("is ordered with the keyboard", async () => {
    replies.library_playlists_list = [mix];
    const router = open("/home");
    const list = within(await screen.findByRole("region", { name: i18n.t("homePage.sections") }));
    const names = () => list.getAllByRole("switch").map((x) => x.getAttribute("aria-label"));
    await vi.waitFor(() => expect(names()).toContain("Picks"));
    const before = names();
    const handles = list.getAllByRole("button", { name: /^Move/ });
    fireEvent.keyDown(handles.at(-1)!, { key: "ArrowUp" });
    expect(names()).toEqual([...before.slice(0, -2), before.at(-1), before.at(-2)]);
    expect(router.state.location.pathname).toBe("/home");
  });
});

describe("Own Themes", () => {
  const colour = (name: string) => screen.getByLabelText(name, { selector: "input[type=color]" });

  it("are made from the one worn, warned about, saved, worn and deleted", async () => {
    const router = open("/settings/theme/new");
    const save = await button("Save theme");
    expect(save).toBeDisabled();
    fireEvent.change(screen.getByRole("textbox", { name: "Theme name" }), { target: { value: "Mine" } });
    fireEvent.change(colour(i18n.t("themes.text")), { target: { value: "#333333" } });
    expect(screen.getAllByText(/Under 4.5:1/).length).toBeGreaterThan(0);
    fireEvent.change(colour(i18n.t("themes.text")), { target: { value: "#ffffff" } });
    expect(screen.queryByText(/Under 4.5:1/)).toBeNull();
    fireEvent.change(colour(i18n.t("themes.background")), { target: { value: "#101820" } });
    fireEvent.click(save);
    await vi.waitFor(() => expect(router.state.location.pathname).toBe("/settings"));
    const [mine] = useSettings.getState().themes;
    expect(mine).toMatchObject({ name: "Mine", base: "dark" });
    expect(useSettings.getState().darkTheme).toBe(mine.id);
    const background = () => document.documentElement.style.getPropertyValue("--k-bg-base");
    expect(background()).toBe("#101820");

    await act(() => router.navigate(`/settings/theme/${mine.id}`));
    fireEvent.click(await button("Delete theme"));
    fireEvent.click(within(await screen.findByRole("alertdialog")).getByRole("button", { name: "Delete theme" }));
    await vi.waitFor(() => expect(useSettings.getState().themes).toEqual([]));
    expect(background()).toBe("#0C0B0A");
  });
});

describe("Saved radios", () => {
  it("bring their seeds and share back", async () => {
    replies.radio_categories = [{ group: "Moods", title: "Chill", params: "p-chill" }];
    replies.radio_build = [track("x")];
    open("/radio");
    fireEvent.click(await button("Add Chill"));
    fireEvent.keyDown(screen.getByRole("slider", { name: "Discovery" }), { key: "ArrowRight" });
    fireEvent.click(await button("Save this radio"));
    fireEvent.click(await button("Remove Chill"));
    expect(await button("Make radio")).toBeDisabled();
    fireEvent.click(await button("Open the radio Chill"));
    await vi.waitFor(() => expect(called("radio_build").at(-1)).toEqual({ seeds: [{ kind: "category", params: "p-chill" }], percentNew: 40 }));
    fireEvent.click(await button("Remove the radio Chill"));
    expect(useRadios.getState()).toEqual([]);
  });
});

describe("Changing the audio of a Track", () => {
  const choose = async () => {
    replies.source_get = "a";
    replies.catalog_search = { songs: [track("a"), track("live")], albums: [], artists: [], playlists: [] };
    replies.catalog_videos = [track("live"), track("clip")];
    open("/album/MPRE1");
    act(() => useUi.setState({ sourceTrack: track("a") }));
    return within(await screen.findByRole("dialog", { name: "Change the audio" }));
  };

  it("offers songs and videos, and remembers the choice", async () => {
    const dialog = await choose();
    fireEvent.click(await dialog.findByRole("button", { name: "Use Song clip" }));
    expect(dialog.queryByRole("button", { name: "Use Song a" })).toBeNull();
    expect(dialog.getAllByRole("listitem")).toHaveLength(3);
    await vi.waitFor(() => expect(called("source_set")).toEqual([{ videoId: "a", sourceId: "clip" }]));
  });

  it("takes a pasted link, and says when it is not a video's", async () => {
    const dialog = await choose();
    replies.catalog_track = track("z");
    const box = dialog.getByRole("searchbox");
    fireEvent.change(box, { target: { value: "https://example.com/z" } });
    expect(await dialog.findByRole("alert")).toHaveTextContent("not the link of a YouTube video");
    fireEvent.change(box, { target: { value: "youtu.be/z" } });
    fireEvent.click(await dialog.findByRole("button", { name: "Use Song z" }));
    await vi.waitFor(() => expect(called("source_set")).toEqual([{ videoId: "a", sourceId: "z" }]));
    expect(called("catalog_track")).toEqual([{ videoId: "z" }]);
  });
});

describe("the keyboard's place", () => {
  it("comes back to where it was when a dialog closes, and a dialog asking for text starts in it", async () => {
    open("/blend");
    const opener = await screen.findByRole("button", { name: "Save my taste file" });
    act(() => opener.focus());
    fireEvent.click(opener);
    expect(await screen.findByRole("textbox", { name: "The name your friend sees" })).toHaveFocus();
    fireEvent.keyDown(document.activeElement!, { key: "Escape" });
    await vi.waitFor(() => expect(opener).toHaveFocus());
    act(() => useUi.setState({ palette: true }));
    expect(await screen.findByRole("combobox", { name: "Command palette" })).toHaveFocus();
    act(() => useUi.setState({ palette: false }));
    await vi.waitFor(() => expect(opener).toHaveFocus());
  });
});
