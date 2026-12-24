import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { act, cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { createMemoryRouter, RouterProvider } from "react-router";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { Providers, routes } from "./App";
import { DEFAULT_SETTINGS } from "./lib/api";
import i18n from "./lib/i18n";
import { emptyQueue } from "./lib/queue";
import { singleQueue, usePlayer, useProgress } from "./player/store";
import { useSettings } from "./stores/settings";
import { useUi } from "./stores/ui";

const invoke = vi.hoisted(() => vi.fn());
vi.mock("@tauri-apps/api/core", () => ({ invoke, isTauri: () => false, convertFileSrc: (p: string) => p }));

let replies: Record<string, unknown>;

beforeEach(async () => {
  replies = {
    library_liked_list: [],
    library_playlists_list: [],
    history_private_get: false,
  };
  invoke.mockReset().mockImplementation(async (command: string, args?: Record<string, unknown>) => {
    const value = replies[command] ?? null;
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

describe("Listening history", () => {
  it("shows a Private session wherever the user is, and ends it from there", async () => {
    let on = false;
    replies.history_private_get = () => on;
    replies.history_private_set = (args: { on: boolean }) => void (on = args.on);
    open("/settings/data");
    const toggle = await screen.findByRole("switch", { name: "Private session" });
    expect(screen.queryByRole("button", { name: /Private session is on/ })).toBeNull();
    fireEvent.click(toggle);
    fireEvent.click(await button(/Private session is on/));
    await vi.waitFor(() => expect(screen.queryByRole("button", { name: /Private session is on/ })).toBeNull());
    expect(called("history_private_set")).toEqual([{ on: true }, { on: false }]);
  });

  it("brings in a history and says what came of it", async () => {
    replies.history_import = () => ({ added: 12, known: 3, skipped: ["user.json"] });
    open("/library/import");
    fireEvent.click(await button(/^Listening history/));
    fireEvent.click(await button("Choose files"));
    expect(await screen.findByText("Added 12 listens; 3 were here already.")).toBeInTheDocument();
    expect(screen.getByText("Not a listening history: user.json")).toBeInTheDocument();
  });

  it("deletes all of the history, or a range of days, after asking", async () => {
    open("/settings/data");
    fireEvent.click(await button("Delete all history"));
    expect(called("history_clear")).toEqual([]);
    fireEvent.click(within(await screen.findByRole("alertdialog")).getByRole("button", { name: "Delete" }));
    await vi.waitFor(() => expect(called("history_clear")).toEqual([{ from: null, to: null }]));

    const range = await button("Delete these days");
    expect(range).toBeDisabled();
    fireEvent.change(screen.getByLabelText("From"), { target: { value: "03/01/2026" } });
    fireEvent.change(screen.getByLabelText("To"), { target: { value: "3/2/2026" } });
    fireEvent.click(range);
    fireEvent.click(within(await screen.findByRole("alertdialog")).getByRole("button", { name: "Delete" }));
    // Whole local days, the last one included.
    await vi.waitFor(() =>
      expect(called("history_clear").at(-1)).toEqual({
        from: new Date(2026, 2, 1).getTime(),
        to: new Date(2026, 2, 3).getTime(),
      }),
    );
  });
});

describe("Choosing a day of the history", () => {
  const field = (name: string) => screen.getByLabelText<HTMLInputElement>(name);
  const type = (name: string, value: string) => {
    fireEvent.change(field(name), { target: { value } });
    fireEvent.blur(field(name));
  };
  /** The day the keyboard is on. */
  const at = () => document.activeElement?.getAttribute("aria-label");

  it("goes through the calendar by keyboard and deletes a single day", async () => {
    open("/settings/data");
    const range = await button("Delete these days");
    type("From", "02/27/2028");
    fireEvent.click(await button("Open calendar: From"));
    const grid = await screen.findByRole("grid", { name: "February 2028" });
    expect(within(grid).getAllByRole("columnheader")[0]).toHaveAttribute("abbr", "Sunday");
    expect(within(grid).getByRole("gridcell", { selected: true })).toHaveTextContent("27");
    expect(at()).toBe("Sunday, February 27, 2028");
    const press = (key: string, more = {}) => fireEvent.keyDown(document.activeElement!, { key, ...more });
    press("ArrowRight");
    press("ArrowRight");
    expect(at()).toBe("Tuesday, February 29, 2028");
    press("PageDown", { shiftKey: true });
    expect(at()).toBe("Wednesday, February 28, 2029");
    press("PageUp", { shiftKey: true });
    press("ArrowDown");
    expect(at()).toBe("Monday, March 6, 2028");
    press("End");
    press("Home");
    expect(at()).toBe("Sunday, March 5, 2028");
    fireEvent.click(document.activeElement!);
    expect(field("From")).toHaveValue("03/05/2028");
    expect(screen.queryByRole("grid")).toBeNull();

    type("To", "2028-03-05");
    expect(field("To")).toHaveValue("03/05/2028");
    fireEvent.click(range);
    const asked = await screen.findByRole("alertdialog");
    expect(asked).toHaveTextContent("Delete the history from 03/05/2028 to 03/05/2028?");
    fireEvent.click(within(asked).getByRole("button", { name: "Delete" }));
    await vi.waitFor(() => expect(called("history_clear")).toEqual([{ from: new Date(2028, 2, 5).getTime(), to: new Date(2028, 2, 6).getTime() }]));
  });

  it("says what is wrong with a day and keeps the button off", async () => {
    open("/settings/data");
    const range = await button("Delete these days");
    type("To", "03/01/2026");
    type("From", "02/30/2026");
    expect(screen.getByRole("alert")).toHaveTextContent("There is no such day");
    expect(field("From")).toBeInvalid();
    expect(range).toBeDisabled();
    type("From", "03/02/2026");
    expect(screen.getByRole("alert")).toHaveTextContent("The first day is after the last one.");
    expect(range).toBeDisabled();
    type("From", "03/01/2026");
    expect(screen.queryByRole("alert")).toBeNull();
    expect(range).toBeEnabled();
  });

  it("starts the week on Monday and writes the day first in Vietnamese", async () => {
    await i18n.changeLanguage("vi");
    open("/settings/data");
    await button("Xoá các ngày này");
    type("Từ ngày", "24/12/2026");
    fireEvent.click(await button("Mở lịch: Từ ngày"));
    const grid = await screen.findByRole("grid", { name: /tháng 12/i });
    expect(within(grid).getAllByRole("columnheader")[0]).toHaveAttribute("abbr", "Thứ Hai");
    expect(at()).toMatch(/Thứ Năm.*24 tháng 12, 2026/);
  });
});

const track = (id: string) => ({ videoId: id, title: `Song ${id}`, artists: ["Artist"], durationSec: 185 });
const queueOf = (...ids: string[]) => ({
  items: ids.map(track),
  order: ids.map((_, i) => i),
  position: 0,
  shuffle: false,
  repeat: "off",
});

describe("Queues", () => {
  const saved = [
    { id: "one", active: false, positionSec: 0, state: queueOf("a") },
    { id: "two", active: true, positionSec: 64, state: queueOf("b", "c") },
  ];
  const lastSaved = () => (called("queues_save").at(-1) as { queues: typeof saved } | undefined)?.queues;

  it("come back after a restart, parked where they were", async () => {
    replies.queues_load = saved;
    open("/settings");
    await vi.waitFor(() => expect(usePlayer.getState().queues).toHaveLength(2));
    expect(usePlayer.getState().status).toBe("paused");
    expect(useProgress.getState().positionSec).toBe(64);
    expect(called("stream_resolve")).toEqual([]);
  });

  it("are made, switched and closed from the Queue panel, and saved", async () => {
    replies.queues_load = saved;
    open("/settings");
    await vi.waitFor(() => expect(usePlayer.getState().queues).toHaveLength(2));
    fireEvent.click(screen.getByRole("button", { name: "Queue" }));
    const panel = screen.getByRole("complementary", { name: "Queue" });
    fireEvent.click(within(panel).getByRole("button", { name: "Queue 1" }));
    expect(within(panel).getByRole("button", { name: "Jump to Song a" })).toBeInTheDocument();
    fireEvent.click(within(panel).getByRole("button", { name: "New Queue" }));
    expect(within(panel).getByText("The Queue is empty.")).toBeInTheDocument();
    await vi.waitFor(() => expect(lastSaved()).toHaveLength(3));
    expect(lastSaved()![1]).toMatchObject({ id: "two", active: false, positionSec: 64 });
    fireEvent.click(within(panel).getByRole("button", { name: "Close this Queue" }));
    await vi.waitFor(() => expect(lastSaved()).toHaveLength(2));
  });

  it("are not overwritten when they could not be loaded", async () => {
    replies.queues_load = () => Promise.reject({ code: "db", message: "broken" });
    open("/settings");
    await screen.findByRole("heading", { name: "Settings" });
    fireEvent.click(screen.getByRole("button", { name: "Queue" }));
    fireEvent.click(screen.getByRole("button", { name: "New Queue" }));
    await new Promise((done) => setTimeout(done, 700));
    expect(called("queues_save")).toEqual([]);
  });

  const chooseBackup = async () =>
    fireEvent.change(await screen.findByLabelText("Restore"), {
      target: { files: [new File(["db"], "kumo-backup.db")] },
    });

  it("are written before a restore and not over what it brings back", async () => {
    replies.queues_load = saved;
    replies.settings_get = { ...DEFAULT_SETTINGS, language: "en", welcomed: true };
    replies.blocks_list = [];
    let restored = () => {};
    replies.backup_restore = () => new Promise<void>((done) => (restored = done));
    open("/settings/data");
    await vi.waitFor(() => expect(usePlayer.getState().queues).toHaveLength(2));
    // A change still waiting to be written.
    act(() => usePlayer.getState().newQueue());
    await chooseBackup();
    await vi.waitFor(() => expect(called("backup_restore")).toHaveLength(1));
    const commands = invoke.mock.calls.map(([command]) => command as string);
    expect(commands.indexOf("queues_save")).toBeLessThan(commands.indexOf("backup_restore"));
    expect(commands).toContain("queues_save");
    invoke.mockClear();
    act(() => usePlayer.getState().newQueue());
    await new Promise((done) => setTimeout(done, 700));
    expect(called("queues_save")).toEqual([]);
    replies.queues_load = [{ id: "old", active: true, positionSec: 5, state: queueOf("z") }];
    await act(async () => restored());
    await vi.waitFor(() => expect(usePlayer.getState().activeQueue).toBe("old"));
    expect(usePlayer.getState().queues).toHaveLength(1);
  });

  it("are written again after a restore that failed", async () => {
    replies.queues_load = saved;
    replies.backup_restore = () => Promise.reject({ code: "invalid_input", message: "Not a Kumo backup" });
    open("/settings/data");
    await vi.waitFor(() => expect(usePlayer.getState().queues).toHaveLength(2));
    await chooseBackup();
    await vi.waitFor(() => expect(useUi.getState().toasts).toHaveLength(1));
    act(() => usePlayer.getState().newQueue());
    await vi.waitFor(() => expect(lastSaved()).toHaveLength(3));
  });
});

const heatmap = () => Array.from({ length: 7 }, () => Array<number>(24).fill(0));
const stats = (more: object = {}) => {
  const map = heatmap();
  map[0][8] = 3;
  return {
    plays: 3,
    listenedSec: 5400,
    tracks: [{ track: track("top"), plays: 2 }],
    artists: [{ name: "Artist", id: "UC1", plays: 3 }],
    albums: [{ title: "Record", browseId: "MPRE1", plays: 3 }],
    heatmap: map,
    years: [2025, 2026],
    streaks: { current: 1, longest: 5, from: "2026-01-02", to: "2026-01-06" },
    days: [],
    differentTracks: 2,
    differentArtists: 1,
    ...more,
  };
};

describe("Statistics", () => {
  it("shows totals, tops and listening hours for the chosen range", async () => {
    replies.stats_get = stats();
    open("/stats");
    expect(await screen.findByRole("link", { name: /Record/ })).toHaveAttribute("href", "/album/MPRE1");
    expect(screen.getByText(/^1 h 30 min · /)).toBeInTheDocument();
    expect(screen.getByTitle("Mon 08:00 · 3 plays")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: /Song top/ })).toHaveTextContent("2 plays");
    const from = (call: unknown) => (call as { from: number | null }).from;
    const days = (n: number) => {
      const now = new Date();
      return new Date(now.getFullYear(), now.getMonth(), now.getDate() - (n - 1)).getTime();
    };
    expect(from(called("stats_get").at(-1))).toBe(days(7));
    fireEvent.click(screen.getByRole("radio", { name: "30 days" }));
    await vi.waitFor(() => expect(from(called("stats_get").at(-1))).toBe(days(30)));
    fireEvent.click(screen.getByRole("radio", { name: "All time" }));
    await vi.waitFor(() => expect(from(called("stats_get").at(-1))).toBeNull());
  });

  it("says so when there is nothing yet, and is in the sidebar", async () => {
    replies.stats_get = stats({ plays: 0, tracks: [], artists: [], albums: [], years: [] });
    open("/stats");
    expect(await screen.findByText(/Nothing to count yet/)).toBeInTheDocument();
    expect(screen.queryByRole("table")).toBeNull();
    expect(screen.getByRole("link", { name: "Statistics" })).toHaveAttribute("href", "/stats");
  });
});

describe("Year in review", () => {
  it("shows the chosen year with the statistics numbers and saves it as an image", async () => {
    const drawn: string[] = [];
    const context = new Proxy(
      { fillText: (text: string) => drawn.push(text), measureText: () => ({ width: 0 }) } as Record<string, unknown>,
      { get: (target, name: string) => target[name] ?? (() => {}), set: () => true },
    );
    const getContext = vi.spyOn(HTMLCanvasElement.prototype, "getContext").mockReturnValue(context as never);
    const png = new Uint8Array([137, 80]);
    HTMLCanvasElement.prototype.toBlob = (done) => done({ arrayBuffer: async () => png.buffer } as Blob);
    replies.stats_get = stats();
    replies.stats_save_card = "C:/Pictures/Kumo/year.png";

    open("/stats");
    fireEvent.click(await screen.findByRole("link", { name: "Year in review" }));
    const year = await screen.findByRole("combobox", { name: "Year" });
    expect(year).toHaveValue("2026");
    expect(await screen.findByText("1 h 30 min")).toBeInTheDocument();
    fireEvent.change(year, { target: { value: "2025" } });
    await vi.waitFor(() =>
      expect(called("stats_get").at(-1)).toEqual({
        from: new Date(2025, 0, 1).getTime(),
        to: new Date(2026, 0, 1).getTime(),
      }),
    );
    fireEvent.click(await button("Save image"));
    await vi.waitFor(() => expect(called("stats_save_card")).toEqual([{ png: [137, 80] }]));
    expect(drawn).toEqual(expect.arrayContaining(["Kumo 2025", "3", "1 h 30 min", "1. Song top", "1. Artist"]));
    await vi.waitFor(() => expect(useUi.getState().toasts.at(-1)?.text).toContain("year.png"));
    getContext.mockRestore();
  });
});

describe("Rule-based playlists", () => {
  const rules = [{ kind: "liked", value: true }];
  const saved = { id: "r1", name: "Fresh", rules };

  it("makes one from conditions", async () => {
    replies.rules_list = [];
    replies.rules_save = "r1";
    replies.rules_preview = [];
    open("/library?tab=rules");
    fireEvent.click(await screen.findByRole("link", { name: "New rule playlist" }));
    const name = await screen.findByRole("textbox", { name: "Playlist name" });
    fireEvent.click(screen.getByRole("button", { name: "Save" }));
    expect(screen.getByRole("alert")).toHaveTextContent("Give it a name");
    fireEvent.change(name, { target: { value: "Rare" } });
    fireEvent.click(screen.getByRole("button", { name: "Add condition" }));
    const second = screen.getAllByRole("combobox", { name: "Condition" })[1];
    fireEvent.change(second, { target: { value: "plays" } });
    fireEvent.change(screen.getAllByRole("combobox", { name: "Comparison" })[1], { target: { value: "atMost" } });
    fireEvent.change(screen.getByRole("spinbutton", { name: "Plays" }), { target: { value: "9" } });
    fireEvent.click(screen.getByRole("button", { name: "Save" }));
    await vi.waitFor(() =>
      expect(called("rules_save")).toEqual([
        {
          id: null,
          name: "Rare",
          rules: [...rules, { kind: "plays", op: "atMost", count: 9, days: null }],
        },
      ]),
    );
  });

  it("takes a tempo range", async () => {
    replies.rules_list = [];
    replies.rules_save = "r1";
    replies.rules_preview = [];
    open("/library?tab=rules");
    fireEvent.click(await screen.findByRole("link", { name: "New rule playlist" }));
    const name = await screen.findByRole("textbox", { name: "Playlist name" });
    fireEvent.change(name, { target: { value: "Run" } });
    fireEvent.change(screen.getByRole("combobox", { name: "Condition" }), { target: { value: "bpm" } });
    fireEvent.change(screen.getByRole("spinbutton", { name: "BPM from" }), { target: { value: "160" } });
    fireEvent.change(screen.getByRole("spinbutton", { name: "BPM to" }), { target: { value: "180" } });
    fireEvent.click(screen.getByRole("button", { name: "Save" }));
    await vi.waitFor(() =>
      expect(called("rules_save")).toEqual([{ id: null, name: "Run", rules: [{ kind: "bpm", min: 160, max: 180 }] }]),
    );
  });

  it("lists what matches now, and loads again after a listen", async () => {
    let tracks = [track("a")];
    replies.rules_list = [saved];
    replies.rules_get = () => ({ playlist: saved, tracks });
    replies.rules_delete = null;
    open("/library?tab=rules");
    fireEvent.click(await screen.findByRole("link", { name: "Fresh" }));
    expect(await screen.findByText("Song a")).toBeInTheDocument();
    tracks = [track("b")];
    act(() => void window.dispatchEvent(new Event("kumo:history")));
    expect(await screen.findByText("Song b")).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "Delete" }));
    fireEvent.click(within(await screen.findByRole("alertdialog")).getByRole("button", { name: "Delete" }));
    await vi.waitFor(() => expect(called("rules_delete")).toEqual([{ id: "r1" }]));
  });
});

describe("Made for you", () => {
  const made = {
    lists: [
      { id: "daylist", part: "morning", tracks: [track("a")] },
      { id: "best-2025", part: null, tracks: [track("b")] },
    ],
    discovery: false,
  };

  it("lists what there is enough for, and saves one as a Library playlist", async () => {
    replies.smart_lists_list = made;
    replies.smart_lists_save = { id: "p9", name: "x", isLiked: false, trackCount: 1 };
    open("/smart-lists");
    expect(await screen.findByRole("link", { name: /Best of 2025/ })).toBeInTheDocument();
    expect(screen.queryByRole("link", { name: /Discovery/ })).toBeNull();
    fireEvent.click(screen.getByRole("link", { name: /Morning daylist/ }));
    expect(await screen.findByText("Song a")).toBeInTheDocument();
    fireEvent.click(await button("Save as Library playlist"));
    await vi.waitFor(() =>
      expect(called("smart_lists_save")).toEqual([
        { name: `Morning daylist · ${new Date().toLocaleDateString("en")}`, tracks: [track("a")] },
      ]),
    );
    await vi.waitFor(() => expect(useUi.getState().toasts.at(-1)?.text).toContain("Saved"));
  });

  it("explains itself when there is not enough history", async () => {
    replies.smart_lists_list = { lists: [], discovery: false };
    open("/smart-lists");
    expect(await screen.findByText(/Listen a while/)).toBeInTheDocument();
    expect(called("smart_lists_discovery")).toEqual([]);
  });

  it("looks Discovery up only when it is opened", async () => {
    replies.smart_lists_list = { lists: [], discovery: true };
    replies.smart_lists_discovery = [track("n")];
    open("/smart-lists");
    fireEvent.click(await screen.findByRole("link", { name: /Discovery/ }));
    expect(await screen.findByText("Song n")).toBeInTheDocument();
    expect(called("smart_lists_discovery")).toHaveLength(1);
  });
});

describe("Export", () => {
  it("saves a playlist in the chosen format and says where it went", async () => {
    const track = { videoId: "a", title: "Song", artists: ["X"], durationSec: 90 };
    replies.library_playlist_get = { playlist: { id: "p1", name: "Road", isLiked: false, trackCount: 1 }, tracks: [track] };
    replies.export_tracks = "C:\\Documents\\Kumo\\Road.csv";
    open("/library/playlist/p1");
    fireEvent.keyDown(await button("Export"), { key: "Enter" });
    fireEvent.click(await screen.findByRole("menuitem", { name: "CSV" }));
    await vi.waitFor(() => expect(called("export_tracks")).toEqual([{ name: "Road", format: "csv", tracks: [track] }]));
    await vi.waitFor(() => expect(useUi.getState().toasts.map((x) => x.text).join()).toContain("Road.csv"));
  });
});

describe("Import", () => {
  const song = (videoId: string, title: string) => ({ videoId, title, artists: ["X"], durationSec: 90 });
  const waiting = (title: string) => ({ title, artists: ["X"], status: "pending", candidates: [], choice: null });

  it("matches a file, lets the user pick again, and saves", async () => {
    replies.import_file = { id: "j", name: "Road", items: [waiting("One"), waiting("Two")] };
    const found = [
      { index: 0, item: { ...waiting("One"), status: "unsure", candidates: [song("a", "One live"), song("b", "One")], choice: 0 } },
      { index: 1, item: { ...waiting("Two"), status: "missing" } },
    ];
    replies.import_step = () => found.shift() ?? null;
    replies.import_save = { id: "p", name: "Road", isLiked: false, trackCount: 1 };
    replies.library_playlist_get = { playlist: replies.import_save, tracks: [] };
    const router = open("/library/import");
    fireEvent.click(await button(/^Playlist file/));
    fireEvent.change(await screen.findByLabelText("Choose a file"), {
      target: { files: [new File(["#EXTM3U"], "Road.m3u")] },
    });
    fireEvent.click(await button("Match Tracks"));
    const pick = await screen.findByRole("combobox", { name: "Track for One" });
    await button("Not found (1)");
    fireEvent.change(pick, { target: { value: "1" } });
    await vi.waitFor(() => expect(called("import_choose")).toEqual([{ id: "j", index: 0, choice: 1 }]));
    fireEvent.click(await button("Save 1 Track"));
    await vi.waitFor(() => expect(router.state.location.pathname).toBe("/library/playlist/p"));
    expect(called("import_save")).toEqual([{ id: "j", name: "Road" }]);
  });

  it("brings in a Spotify library, without the lists left out", async () => {
    const at = (item: object, ...places: [number, number][]) => ({ ...item, places: places.map(([list, at]) => ({ list, at })) });
    const list = (kind: string, name = "") => ({ kind, name, on: true });
    replies.import_spotify = {
      id: "s",
      name: "Spotify",
      lists: [list("liked"), list("playlist", "Road"), list("artists")],
      items: [at(waiting("One"), [0, 0], [1, 1]), at(waiting("Two"), [1, 0]), at(waiting("Ana"), [2, 0])],
    };
    const found = [{ index: 0, item: at({ ...waiting("One"), status: "sure", candidates: [song("a", "One")], choice: 0 }, [0, 0], [1, 1]) }];
    replies.import_step = () => found.shift() ?? null;
    replies.import_save_lists = { tracks: 1, playlists: 0, albums: 0, artists: 0 };
    const router = open("/library/import");
    fireEvent.click(await button("Choose the zip file"));
    await screen.findByText("Matched 0 of 3");
    fireEvent.click(await screen.findByRole("checkbox", { name: "Road (2)" }));
    fireEvent.click(await screen.findByRole("checkbox", { name: "Artists (1)" }));
    expect(called("import_lists").at(-1)).toEqual({ id: "s", on: [true, false, false] });
    await screen.findByText("Matched 0 of 1");
    fireEvent.click(await button("Match Tracks"));
    fireEvent.click(await button("Add 1 item to the Library"));
    await vi.waitFor(() => expect(router.state.location.pathname).toBe("/library"));
    expect(called("import_save_lists")).toEqual([{ id: "s" }]);
  });

  it("picks up an import left earlier", async () => {
    replies.import_current = { id: "j", name: "Old", items: [waiting("One")] };
    open("/library/import");
    await screen.findByText("Matched 0 of 1");
    await button("Match Tracks");
  });
});

describe("Last.fm", () => {
  const status = (userName: string | null) => ({ supported: true, userName, waiting: 0, refused: false });

  it("connects with the user's own key once they said yes in the browser", async () => {
    replies.scrobble_status = status(null);
    open("/settings/accounts");
    const lastfm = within(await screen.findByRole("region", { name: "Last.fm" }));
    fireEvent.change(await lastfm.findByLabelText("API key"), { target: { value: "k" } });
    fireEvent.change(lastfm.getByLabelText("Shared secret"), { target: { value: "s" } });
    fireEvent.click(lastfm.getByRole("button", { name: "Connect" }));
    const finish = await lastfm.findByRole("button", { name: "I allowed it" });
    expect(called("lastfm_start")).toEqual([{ key: "k", secret: "s" }]);
    replies.lastfm_finish = status("ana");
    fireEvent.click(finish);
    expect(await lastfm.findByText("Connected as ana")).toBeTruthy();
    fireEvent.click(lastfm.getByRole("button", { name: "Disconnect" }));
    await waitFor(() => expect(called("scrobble_sign_out")).toEqual([{ service: "lastfm" }]));
  });
});
