import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { cleanup, fireEvent, render, screen, within } from "@testing-library/react";
import { createMemoryRouter, RouterProvider } from "react-router";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { Providers, routes } from "./App";
import { DEFAULT_SETTINGS } from "./lib/api";
import i18n from "./lib/i18n";
import { emptyQueue } from "./lib/queue";
import { usePlayer, useProgress } from "./player/store";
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
  usePlayer.setState({ queue: emptyQueue(), status: "idle", error: null });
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
