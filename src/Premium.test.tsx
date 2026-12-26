import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { act, cleanup, fireEvent, render, screen } from "@testing-library/react";
import { createMemoryRouter, RouterProvider } from "react-router";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { Providers, routes } from "./App";
import { DEFAULT_SETTINGS } from "./lib/api";
import i18n from "./lib/i18n";
import { emptyQueue } from "./lib/queue";
import { singleQueue, usePlayer } from "./player/store";
import { useSettings } from "./stores/settings";

const invoke = vi.hoisted(() => vi.fn());
vi.mock("@tauri-apps/api/core", () => ({ invoke, isTauri: () => false, convertFileSrc: (p: string) => p }));
vi.mock("@tauri-apps/api/event", () => ({ listen: async () => () => {} }));

let replies: Record<string, unknown>;

beforeEach(async () => {
  replies = {
    library_liked_list: [],
    library_playlists_list: [],
    history_private_get: false,
    premium_status: { supported: true, signedIn: false },
  };
  invoke.mockReset().mockImplementation(async (command: string) => replies[command] ?? null);
  usePlayer.setState({ ...singleQueue(), queue: emptyQueue(), status: "idle", error: null, stream: null });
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

const called = (command: string) => invoke.mock.calls.filter(([c]) => c === command);
const toggle = () => screen.findByRole("switch", { name: "Max quality (256 kbps)" });

describe("YouTube Premium audio", () => {
  it("is off until turned on, and signs in and out", async () => {
    open("/settings/accounts");
    expect(await toggle()).not.toBeChecked();
    replies.premium_sign_in = { supported: true, signedIn: true };
    fireEvent.click(await screen.findByRole("button", { name: "Sign in to YouTube" }));
    replies.premium_sign_out = { supported: true, signedIn: false };
    fireEvent.click(await screen.findByRole("button", { name: "Sign out of YouTube" }));
    await screen.findByRole("button", { name: "Sign in to YouTube" });
    fireEvent.click(await toggle());
    await vi.waitFor(() =>
      expect(called("settings_set").at(-1)?.[1]).toMatchObject({ settings: { maxQuality: true } }),
    );
  });

  it("sends listens to the history only once turned on, and says when that stopped working", async () => {
    open("/settings/accounts");
    const history = () => screen.findByRole("switch", { name: "Send listens to the YouTube Music history" });
    expect(await history()).toBeDisabled();
    replies.premium_sign_in = { supported: true, signedIn: true, historyRefused: true };
    fireEvent.click(await screen.findByRole("button", { name: "Sign in to YouTube" }));
    await vi.waitFor(async () => expect(await history()).toBeEnabled());
    expect(await history()).not.toBeChecked();
    expect(screen.queryByText(/listens are not sent/)).toBeNull();
    fireEvent.click(await history());
    expect(await screen.findByText(/listens are not sent/)).toBeInTheDocument();
    expect(called("settings_set").at(-1)?.[1]).toMatchObject({ settings: { youtubeHistory: true } });
  });

  it("cannot sign in where there is nowhere safe to keep the session", async () => {
    replies.premium_status = { supported: false, signedIn: false };
    open("/settings/accounts");
    await screen.findByText("Signing in needs Windows.");
    expect(screen.queryByRole("button", { name: "Sign in to YouTube" })).toBeNull();
  });

  it("says whether the song playing is the 256 kbps one, and why not", async () => {
    open("/");
    const stream = { url: "u", mimeType: 'audio/webm; codecs="opus"', bitrate: 256_000 };
    act(() => usePlayer.setState({ stream: { ...stream, max: "max" } }));
    expect((await screen.findByTestId("codec-badge")).textContent).toBe("MAX · Opus 256 kbps");
    act(() => usePlayer.setState({ stream: { ...stream, bitrate: 140_000, max: "refused" } }));
    const badge = screen.getByTestId("codec-badge");
    expect(badge.textContent).toBe("Opus 140 kbps · not Max");
    expect(badge.title).toBe("YouTube did not accept the session. Sign in again in Settings.");
  });
});
