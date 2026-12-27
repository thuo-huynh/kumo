import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { act, cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { createMemoryRouter, RouterProvider } from "react-router";
import { afterEach, beforeEach, expect, it, vi } from "vitest";
import { Providers, routes } from "./App";
import { DEFAULT_SETTINGS, type Track } from "./lib/api";
import i18n from "./lib/i18n";
import { currentTrack, emptyQueue } from "./lib/queue";
import { useHeard, type Part, type Show, type ShowKind } from "./lib/shows";
import { SwitchableEngine } from "./player/switch";
import { usePlayer, useProgress } from "./player/store";
import { useSettings } from "./stores/settings";
import { useUi } from "./stores/ui";

const invoke = vi.hoisted(() => vi.fn());
vi.mock("@tauri-apps/api/core", () => ({ invoke, isTauri: () => false, convertFileSrc: (p: string) => p }));
vi.mock("@tauri-apps/api/event", () => ({ listen: async () => () => {} }));

const show = (kind: ShowKind, saved = false): Show => ({
  id: kind === "book" ? "book:show-1" : "pod:show-1",
  kind,
  source: "https://example.org/feed",
  title: kind === "book" ? "Old Tales" : "Night Talk",
  author: "Ana",
  coverUrl: null,
  saved,
});
const part = (kind: ShowKind, n: number): Part => ({
  track: {
    videoId: `${kind === "book" ? "book" : "pod"}:${n}`,
    title: `Part ${n}`,
    artists: [show(kind).title],
    album: { title: show(kind).title, browseId: show(kind).id },
    durationSec: 600,
  } as Track,
  publishedAt: kind === "book" ? null : Date.UTC(2026, 0, n),
});

let replies: Record<string, unknown>;
const called = (command: string) => invoke.mock.calls.filter(([c]) => c === command).map(([, args]) => args);
const button = (name: string | RegExp) => screen.findByRole("button", { name });
const openTab = async (name: string) => fireEvent.mouseDown(await screen.findByRole("tab", { name }), { button: 0 });
const playing = () => currentTrack(usePlayer.getState().queue)?.videoId;
const shelf = (kind: ShowKind) => ({ shows: [show(kind, true)], unfinished: [part(kind, 2)], latest: [] });

beforeEach(async () => {
  replies = {
    library_playlists_list: [],
    library_liked_list: [],
    downloads_list: [],
    downloads_offline: [],
    downloads_lists: [],
    settings_set: null,
    spoken_shelf: shelf("podcast"),
    spoken_search: [show("podcast")].map(({ id: _id, saved: _saved, ...found }) => found),
    spoken_books: [show("book")].map(({ id: _id, saved: _saved, ...found }) => found),
    spoken_chart: [],
    spoken_book_list: [],
    region: "VN",
    spoken_open: "pod:show-1",
    spoken_show: {
      show: show("podcast"),
      about: [[{ text: "Hello" }]],
      parts: [part("podcast", 3), part("podcast", 2)],
    },
    spoken_details: {
      notes: [[{ text: "At 1:05 see " }, { text: "the site", href: "https://example.org/" }]],
      people: ["Bo"],
      chapters: [
        { startSec: 0, title: "Opening" },
        { startSec: 90, title: "The long story" },
      ],
      transcript: [{ startSec: 0, speaker: "Bo", text: "Good evening" }],
    },
  };
  invoke.mockReset().mockImplementation(async (command: string, args: unknown) => {
    const reply = replies[command];
    return typeof reply === "function" ? reply(args) : reply;
  });
  vi.spyOn(SwitchableEngine.prototype, "play").mockResolvedValue();
  usePlayer.setState({ queue: emptyQueue(), status: "idle", error: null, stream: null });
  useHeard.setState({}, true);
  useUi.setState({ toasts: [], nowPlaying: false, nowTab: "lyrics", palette: false, mini: null, queueOpen: false });
  useSettings.setState({ ...DEFAULT_SETTINGS, language: "en", welcomed: true });
  await i18n.changeLanguage("en");
});
afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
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

it("searches podcasts by words and opens one", async () => {
  const router = open("/podcasts");
  expect(await screen.findByRole("region", { name: "In progress" })).toBeTruthy();
  fireEvent.change(await screen.findByRole("searchbox", { name: /RSS/ }), { target: { value: "night" } });
  fireEvent.click(await button("Search"));
  await screen.findByRole("heading", { name: "Results" });
  expect(called("spoken_search")).toEqual([{ query: "night" }]);
  fireEvent.click(await button(/Night Talk/));
  await waitFor(() => expect(router.state.location.pathname).toBe("/album/pod:show-1"));
  expect(called("spoken_open")).toEqual([{ kind: "podcast", source: "https://example.org/feed" }]);
});

it("opens a feed by its address", async () => {
  open("/podcasts");
  fireEvent.change(await screen.findByRole("searchbox", { name: /RSS/ }), {
    target: { value: " https://a.example/rss " },
  });
  fireEvent.click(await button("Open feed"));
  await waitFor(() => expect(called("spoken_open")).toEqual([{ kind: "podcast", source: "https://a.example/rss" }]));
  expect(called("spoken_search")).toEqual([]);
});

it("subscribes, plays one episode, and marks one as played", async () => {
  open("/album/pod:show-1");
  fireEvent.click(await button("Subscribe"));
  await button("Subscribed");
  expect(called("spoken_save")).toEqual([{ id: "pod:show-1", saved: true }]);
  fireEvent.click(await button("Play Part 2"));
  expect(usePlayer.getState().queue.items.map((x) => x.videoId)).toEqual(["pod:2"]);
  fireEvent.click(screen.getAllByRole("button", { name: "Mark as played" })[0]);
  expect(called("spoken_set_heard")).toEqual([{ id: "pod:3", positionSec: 0, played: true }]);
  await button("Mark as not played");
});

it("goes on in a book at the chapter left, with the rest after it", async () => {
  replies.spoken_show = { show: show("book"), about: [], parts: [1, 2, 3].map((n) => part("book", n)) };
  useHeard.setState({ "book:1": { positionSec: 0, played: true }, "book:2": { positionSec: 50, played: false } });
  open("/album/book:show-1");
  expect(await screen.findByText(/9:10 left/)).toBeTruthy();
  fireEvent.click(await button("Continue"));
  expect(playing()).toBe("book:2");
  expect(usePlayer.getState().queue.items).toHaveLength(3);
});

it("finds books by genre and language, page by page", async () => {
  replies.spoken_shelf = { shows: [], unfinished: [], latest: [] };
  open("/audiobooks");
  await screen.findByText(/^No books on your shelf yet\./);
  fireEvent.click(await button("Poetry"));
  fireEvent.change(screen.getByRole("combobox", { name: "Language" }), { target: { value: "2" } });
  fireEvent.click(await button("Next page"));
  await waitFor(() =>
    expect(called("spoken_books")).toEqual([
      { query: "", genre: 25, language: 0, page: 1 },
      { query: "", genre: 25, language: 2, page: 1 },
      { query: "", genre: 25, language: 2, page: 2 },
    ]),
  );
});

it("shows chapters, transcript and notes in place of lyrics", async () => {
  open("/podcasts");
  act(() => {
    usePlayer.getState().playQueue([part("podcast", 2).track]);
    useProgress.setState({ positionSec: 95, durationSec: 600 });
    useUi.setState({ nowPlaying: true });
  });
  const panel = within(await screen.findByRole("region", { name: "Content" }));
  const chapter = await panel.findByRole("button", { name: /The long story/ });
  expect(chapter.getAttribute("aria-current")).toBe("true");
  const seek = vi.fn();
  const own = usePlayer.getState().seek;
  act(() => usePlayer.setState({ seek }));
  fireEvent.click(panel.getByRole("button", { name: /Opening/ }));
  expect(seek).toHaveBeenLastCalledWith(0);
  await openTab("Transcript");
  expect(panel.getByText("Bo")).toBeTruthy();
  await openTab("Notes");
  fireEvent.click(panel.getByRole("button", { name: "1:05" }));
  expect(seek).toHaveBeenLastCalledWith(65);
  fireEvent.click(panel.getByRole("button", { name: "the site" }));
  act(() => usePlayer.setState({ seek: own }));
  expect(called("open_link")).toEqual([{ url: "https://example.org/" }]);
  expect(called("lyrics_get")).toEqual([]);
  expect(screen.queryByRole("button", { name: "Like" })).toBeNull();
});

const listen = (kind: ShowKind) => {
  open("/podcasts");
  act(() => {
    usePlayer.getState().playQueue([part(kind, 2).track]);
    useProgress.setState({ positionSec: 5, durationSec: 600 });
    useUi.setState({ nowPlaying: true });
  });
};

it("takes the transcript from YouTube when the podcast has none", async () => {
  Object.assign(replies.spoken_details as object, { chapters: [], transcript: [] });
  replies.spoken_captions = {
    transcript: [
      { startSec: 0, speaker: null, text: "Good evening" },
      { startSec: 4, speaker: null, text: "Tonight we talk of clocks" },
    ],
    captionsOf: "video",
  };
  listen("podcast");
  const line = await button(/Tonight we talk of clocks/);
  expect(line.getAttribute("aria-current")).toBe("true");
  expect(called("spoken_captions")).toEqual([{ id: "pod:2" }]);
  // The list moves by itself, and must not take where the words come from out of view.
  expect((await button("Captions from YouTube")).closest(".overflow-y-auto")).toBeNull();
  fireEvent.click(await button("Captions from YouTube"));
  expect(called("open_link")).toEqual([{ url: "https://www.youtube.com/watch?v=video" }]);
});

it("says that there is no transcript, or that it could not be fetched", async () => {
  Object.assign(replies.spoken_details as object, { chapters: [], transcript: [] });
  invoke.mockImplementation(async (command: string) => {
    if (command === "spoken_captions" && !replies[command]) throw { code: "network", message: "offline" };
    return replies[command];
  });
  listen("podcast");
  const panel = within(await screen.findByRole("region", { name: "Content" }));
  expect(await panel.findByText(/could not be fetched from YouTube/)).toBeTruthy();
  replies.spoken_captions = { transcript: [], captionsOf: null };
  fireEvent.click(panel.getByRole("button", { name: "Retry" }));
  expect(await panel.findByText(/YouTube has no captions of this episode/)).toBeTruthy();
});

it("looks for captions only when the transcript is opened, and never for a book", async () => {
  Object.assign(replies.spoken_details as object, { transcript: [] });
  listen("podcast");
  await screen.findByRole("tab", { name: "Chapters" });
  screen.getByRole("tab", { name: "Transcript" });
  expect(called("spoken_captions")).toEqual([]);
  act(() => usePlayer.getState().playQueue([part("book", 2).track]));
  await button(/Opening/);
  await waitFor(() => expect(screen.queryByRole("tab", { name: "Transcript" })).toBeNull());
  expect(called("spoken_captions")).toEqual([]);
});

it("plays spoken words at their own speed, and trims only with the native engine", async () => {
  const speed = vi.spyOn(SwitchableEngine.prototype, "setSpeed");
  open("/podcasts");
  act(() => {
    useSettings.setState({ audioEngine: "webview", playbackSpeed: 100, spokenSpeed: 150 });
    usePlayer.getState().playQueue([part("podcast", 2).track]);
    useUi.setState({ nowPlaying: true });
  });
  expect(speed).toHaveBeenLastCalledWith(1.5);
  expect((await button("Trim silence")).hasAttribute("disabled")).toBe(true);
  act(() => useSettings.setState({ audioEngine: "native", trimSilence: true }));
  await waitFor(() => expect(called("engine_sound").at(-1)?.sound).toMatchObject({ trimSilence: true }));
  act(() => usePlayer.getState().playQueue([{ videoId: "song", title: "Song", artists: [], durationSec: 9 }]));
  expect(speed).toHaveBeenLastCalledWith(1);
  await waitFor(() => expect(called("engine_sound").at(-1)?.sound).toMatchObject({ trimSilence: false }));
});

const popular = (kind: ShowKind, count: number, name = "Popular") =>
  Array.from({ length: count }, (_, i) => ({ kind, source: `https://${name}.example/${i}`, title: `${name} ${i}`, author: "Bo", coverUrl: null }));
const regionOf = async (name: string) => within(await screen.findByRole("region", { name }));

it("gives who follows nothing the podcasts popular in their country", async () => {
  replies.spoken_shelf = { shows: [], unfinished: [], latest: [] };
  replies.spoken_chart = ({ country }: { country: string }) => {
    if (country === "GL") throw { code: "not_found", message: "" };
    return popular("podcast", 30, country);
  };
  const router = open("/podcasts");
  await screen.findByText(/popular podcasts below/);
  const chart = await regionOf("Popular podcasts");
  expect(await chart.findByText("The Apple Podcasts chart of Vietnam")).toBeTruthy();
  expect(await chart.findAllByRole("button", { name: /^VN/ })).toHaveLength(30);
  const country = chart.getByRole("combobox", { name: "Country of the popular lists" });
  fireEvent.change(country, { target: { value: "GL" } });
  await chart.findByText("Apple has no chart for Greenland. Choose another country.");
  fireEvent.change(country, { target: { value: "FR" } });
  fireEvent.click(await chart.findByRole("button", { name: /^FR 3Bo/ }));
  await waitFor(() => expect(router.state.location.pathname).toBe("/album/pod:show-1"));
  expect(called("spoken_open")).toEqual([{ kind: "podcast", source: "https://FR.example/3" }]);
  expect(useSettings.getState().country).toBe("FR");
});

it("keeps the user's podcasts first when the chart cannot be read", async () => {
  replies.spoken_chart = () => {
    throw { code: "network", message: "" };
  };
  open("/podcasts");
  await regionOf("Subscriptions");
  const chart = await regionOf("Popular podcasts");
  await chart.findByRole("button", { name: "Retry" });
  const names = screen.getAllByRole("region").map((x) => x.getAttribute("aria-label"));
  expect(names.indexOf("Subscriptions")).toBeLessThan(names.indexOf("Popular podcasts"));
  replies.spoken_chart = popular("podcast", 1);
  fireEvent.click(chart.getByRole("button", { name: "Retry" }));
  await chart.findByText("Popular 0");
});

it("lists books by language: the interface's where there are enough, else English", async () => {
  const some: Record<number, number> = { 1: 40, 2: 40, 98: 3 };
  replies.spoken_book_list = ({ order, language, page }: { order: string; language: number; page: number }) => {
    if (order === "recent" && language === 2) throw { code: "network", message: "" };
    return popular("book", some[language], `${order}-${language}-${page}`);
  };
  useSettings.setState({ language: "vi" });
  await i18n.changeLanguage("vi");
  open("/audiobooks");
  const english = await regionOf("Nghe nhiều nhất · Tiếng Anh");
  expect(await english.findAllByRole("button", { name: /^popular-1-1/ })).toHaveLength(12);
  await regionOf("Mới thêm · Tiếng Anh");

  fireEvent.change(screen.getByRole("combobox", { name: "Ngôn ngữ" }), { target: { value: "2" } });
  const french = await regionOf("Nghe nhiều nhất · Tiếng Pháp");
  // One that fails leaves the other alone, and nothing is searched for.
  await (await regionOf("Mới thêm · Tiếng Pháp")).findByRole("button", { name: "Thử lại" });
  expect(called("spoken_books")).toEqual([]);
  fireEvent.click(french.getByRole("button", { name: "Xem tất cả Nghe nhiều nhất · Tiếng Pháp" }));
  await waitFor(() => expect(screen.getAllByRole("button", { name: /^popular-2-1/ })).toHaveLength(40));
  fireEvent.click(await button("Trang sau"));
  expect(await screen.findAllByRole("button", { name: /^popular-2-2/ })).toHaveLength(40);
});
