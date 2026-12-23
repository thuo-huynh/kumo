import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { act, cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { createMemoryRouter, RouterProvider } from "react-router";
import { afterEach, beforeEach, expect, it, vi } from "vitest";
import { Providers, routes } from "./App";
import { DEFAULT_SETTINGS, type Track } from "./lib/api";
import i18n from "./lib/i18n";
import type { LocalFile } from "./lib/local";
import { emptyQueue } from "./lib/queue";
import type { EngineEvent } from "./player/engine";
import { SwitchableEngine } from "./player/switch";
import { usePlayer } from "./player/store";
import { useSettings } from "./stores/settings";
import { useUi } from "./stores/ui";

const invoke = vi.hoisted(() => vi.fn());
vi.mock("@tauri-apps/api/core", () => ({ invoke, isTauri: () => false, convertFileSrc: (p: string) => p }));
vi.mock("@tauri-apps/api/event", () => ({ listen: async () => () => {} }));

const ALBUM = "local:album-1";
const file = (id: string, change: Partial<LocalFile["info"]> = {}, error: string | null = null): LocalFile => {
  const info: LocalFile["info"] = {
    title: `Song ${id}`,
    artists: ["Ana"],
    album: "Home tapes",
    albumArtist: null,
    year: 2001,
    genre: null,
    trackNo: null,
    discNo: null,
    durationSec: 3,
    mime: "audio/flac",
    cover: false,
    ...change,
  };
  const track: Track = {
    videoId: `local:${id}`,
    title: info.title,
    artists: info.artists,
    album: { title: info.album!, browseId: ALBUM },
    durationSec: 3,
  };
  return { track, path: `D:\\Music\\Tapes\\${id}.flac`, folder: "D:\\Music", dir: "Tapes", info, error };
};
let replies: Record<string, unknown>;
const called = (command: string) => invoke.mock.calls.filter(([c]) => c === command).map(([, args]) => args);

beforeEach(async () => {
  replies = {
    library_playlists_list: [],
    library_liked_list: [],
    downloads_list: [],
    downloads_offline: [],
    downloads_lists: [],
    settings_set: null,
    local_list: {
      folders: [
        { path: "D:\\Music", missing: false },
        { path: "E:\\USB", missing: true },
      ],
      files: [
        file("b", { trackNo: 2 }),
        file("a", { trackNo: 1, artists: ["Bo"] }),
        file("bad", {}, "not an audio file"),
      ],
    },
  };
  invoke.mockReset().mockImplementation(async (command: string) => {
    if (command in replies) return replies[command];
    return undefined;
  });
  usePlayer.setState({ queue: emptyQueue(), status: "idle", error: null, stream: null });
  useUi.setState({ toasts: [], nowPlaying: false, palette: false, mini: null, queueOpen: false, taggingId: null });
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
}
const click = async (name: string | RegExp) => fireEvent.click(await screen.findByRole("button", { name }));

it("shows albums, folders that are away and files that cannot be read", async () => {
  open("/local");
  expect(await screen.findByRole("link", { name: /Home tapes/ })).toHaveAttribute("href", `/album/${ALBUM}`);
  expect(screen.getByText("This folder is not there now")).toBeInTheDocument();
  expect(screen.getByText("1 file could not be read")).toBeInTheDocument();
  expect(screen.getByText("not an audio file")).toBeInTheDocument();
});

it("plays an album in track order without asking the Catalog", async () => {
  open(`/album/${ALBUM}`);

  const main = within(await screen.findByRole("main"));
  fireEvent.click(await main.findByRole("button", { name: "Play all" }));
  expect(usePlayer.getState().queue.items.map((t) => t.videoId)).toEqual(["local:a", "local:b"]);
  expect(called("catalog_album")).toEqual([]);
});

it("groups by Artist and by folder", async () => {
  open("/local?tab=artists");
  await click(/^Bo/);
  expect(await screen.findByText("Song a")).toBeInTheDocument();
  expect(screen.queryByText("Song b")).toBeNull();
  cleanup();
  open("/local?tab=folders");
  expect(await screen.findByRole("button", { name: /Music \/ Tapes/ })).toHaveTextContent("2");
});

it("adds, scans and lets go of folders", async () => {
  open("/local");
  await click("Add a folder");
  await waitFor(() => expect(called("local_add_folder")).toHaveLength(1));
  await click("Scan again");
  await waitFor(() => expect(called("local_rescan")).toHaveLength(1));
  await click("Stop using E:\\USB");
  await waitFor(() => expect(called("local_remove_folder")).toEqual([{ path: "E:\\USB" }]));
});

it("writes tags only on Save", async () => {
  open("/local?tab=files");
  await screen.findByText("Song b");
  act(() => useUi.setState({ taggingId: "local:b" }));
  fireEvent.change(await screen.findByLabelText("Title"), { target: { value: "New name" } });
  fireEvent.change(screen.getByLabelText(/^Artists,/), { target: { value: "Ana; Cy" } });
  await click("Cancel");
  expect(called("local_edit")).toEqual([]);

  act(() => useUi.setState({ taggingId: "local:b" }));
  // What was not saved is gone.
  expect(await screen.findByLabelText("Title")).toHaveValue("Song b");
  fireEvent.change(screen.getByLabelText(/^Artists,/), { target: { value: "Ana; Cy" } });
  replies.local_edit = null;
  await click("Save to the file");
  await waitFor(() => expect(useUi.getState().taggingId).toBeNull());
  expect(called("local_edit")).toEqual([
    {
      id: "local:b",
      edit: expect.objectContaining({
        title: "Song b",
        artists: ["Ana", "Cy"],
        trackNo: 2,
        cover: null,
        removeCover: false,
      }),
    },
  ]);
});

it("finds local files in Search", async () => {
  replies.library_search = [file("a").track];
  open("/search?q=song");
  const own = await screen.findByRole("region", { name: "In your Library and on this computer" });
  expect(own).toHaveTextContent("Song a");
});

const fake = () => {
  const handlers = new Map<EngineEvent, (url?: string) => void>();
  return {
    load: vi.fn(),
    play: vi.fn(async () => {}),
    pause: vi.fn(),
    seek: vi.fn(),
    setVolume: vi.fn(),
    setMuted: vi.fn(),
    getPosition: () => 0,
    getDuration: () => 0,
    getError: () => "",
    on: (event: EngineEvent, handler: (url?: string) => void) => void handlers.set(event, handler),
    fire: (event: EngineEvent) => handlers.get(event)?.(),
  };
};

it("plays with the native engine only what the WebView cannot", async () => {
  const webview = fake();
  const native = fake();
  const engine = new SwitchableEngine({ webview: () => webview, native: () => native });
  const failed = vi.fn();
  engine.on("error", failed);
  const own = (id: string) => `http://kumo-audio.localhost/${id}`;

  engine.load(own("local%3Aalac?native"));
  expect(native.load).toHaveBeenCalledTimes(1);
  engine.load(own("local%3Amp3"));
  await engine.play();
  expect(webview.load).toHaveBeenCalledWith(own("local%3Amp3"));

  webview.fire("error");
  expect(failed).not.toHaveBeenCalled();
  expect(native.load).toHaveBeenLastCalledWith(own("local%3Amp3"));
  expect(native.play).toHaveBeenCalled();
  native.fire("error");
  expect(failed).toHaveBeenCalledTimes(1);

  engine.load("https://example.com/a");
  webview.fire("error");
  expect(failed).toHaveBeenCalledTimes(2);
});
