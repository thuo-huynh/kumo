import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { cleanup, fireEvent, render, screen, within } from "@testing-library/react";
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
    open("/settings");
    const toggle = await screen.findByRole("checkbox", { name: "Private session" });
    expect(screen.queryByRole("button", { name: /Private session is on/ })).toBeNull();
    fireEvent.click(toggle);
    fireEvent.click(await button(/Private session is on/));
    await vi.waitFor(() => expect(screen.queryByRole("button", { name: /Private session is on/ })).toBeNull());
    expect(called("history_private_set")).toEqual([{ on: true }, { on: false }]);
  });

  it("deletes all of the history, or a range of days, after asking", async () => {
    open("/settings");
    fireEvent.click(await button("Delete all history"));
    expect(called("history_clear")).toEqual([]);
    fireEvent.click(within(await screen.findByRole("alertdialog")).getByRole("button", { name: "Delete" }));
    await vi.waitFor(() => expect(called("history_clear")).toEqual([{ from: null, to: null }]));

    const range = await button("Delete these days");
    expect(range).toBeDisabled();
    fireEvent.change(screen.getByLabelText("From"), { target: { value: "2026-03-01" } });
    fireEvent.change(screen.getByLabelText("To"), { target: { value: "2026-03-02" } });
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
    await vi.waitFor(() => expect(lastSaved()).toHaveLength(3), { timeout: 2000 });
    expect(lastSaved()![1]).toMatchObject({ id: "two", active: false, positionSec: 64 });
    fireEvent.click(within(panel).getByRole("button", { name: "Close this Queue" }));
    await vi.waitFor(() => expect(lastSaved()).toHaveLength(2), { timeout: 2000 });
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
    ...more,
  };
};

describe("Statistics", () => {
  it("shows totals, tops and listening hours for the chosen range", async () => {
    replies.stats_get = stats();
    open("/stats");
    expect(await screen.findByRole("link", { name: /Record/ })).toHaveAttribute("href", "/album/MPRE1");
    expect(screen.getByText("1 h 30 min")).toBeInTheDocument();
    expect(screen.getByTitle("Mon 08:00 · 3 plays")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: /Song top/ })).toHaveTextContent("2 plays");
    const from = (call: unknown) => (call as { from: number | null }).from;
    const days = (n: number) => {
      const now = new Date();
      return new Date(now.getFullYear(), now.getMonth(), now.getDate() - (n - 1)).getTime();
    };
    expect(from(called("stats_get").at(-1))).toBe(days(7));
    fireEvent.click(screen.getByRole("button", { name: "30 days" }));
    await vi.waitFor(() => expect(from(called("stats_get").at(-1))).toBe(days(30)));
    fireEvent.click(screen.getByRole("button", { name: "All time" }));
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
