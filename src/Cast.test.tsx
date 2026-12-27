import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { act, cleanup, fireEvent, render, screen } from "@testing-library/react";
import { createMemoryRouter, RouterProvider } from "react-router";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { Providers, routes } from "./App";
import { DEFAULT_SETTINGS } from "./lib/api";
import i18n from "./lib/i18n";
import { connectCast, tauriCast, useCast } from "./player/cast";
import { output, usePlayer, useProgress } from "./player/store";
import { useSettings } from "./stores/settings";

const invoke = vi.hoisted(() => vi.fn());
const events = vi.hoisted(() => new Map<string, (e: { payload: unknown }) => void>());
vi.mock("@tauri-apps/api/core", () => ({ invoke, isTauri: () => false, convertFileSrc: (p: string) => p }));
vi.mock("@tauri-apps/api/event", () => ({
  listen: async (name: string, handler: (e: { payload: unknown }) => void) => {
    events.set(name, handler);
    return () => {};
  },
}));

const replies: Record<string, unknown> = {
  cast_discover: [{ id: "cast:1", name: "Living room", kind: "chromecast" }],
  cast_connect: { session: 3, name: "Living room", volume: 0.4 },
  catalog_home: [],
  catalog_cached: null,
  spotify_status: { supported: false, signedIn: false, name: "", sync: { running: false, syncedAt: null, error: null, skipped: [] } },
};

beforeEach(async () => {
  invoke.mockReset().mockImplementation(async (command: string) => replies[command] ?? []);
  useCast.setState({ name: null, connecting: null, lost: null });
  useSettings.setState({ ...DEFAULT_SETTINGS, language: "en", welcomed: true });
  await i18n.changeLanguage("en");
});
afterEach(cleanup);

describe("casting from the player bar", () => {
  it("lists devices, casts to one and says when it is lost", async () => {
    connectCast({ usePlayer, useProgress }, output, tauriCast);
    render(
      <QueryClientProvider client={new QueryClient()}>
        <Providers>
          <RouterProvider router={createMemoryRouter(routes, { initialEntries: ["/"] })} />
        </Providers>
      </QueryClientProvider>,
    );
    fireEvent.click(await screen.findByRole("button", { name: "Play on a speaker or TV" }));
    fireEvent.click(await screen.findByRole("button", { name: /Living room/ }));
    expect(await screen.findByText("Playing on Living room")).toBeInTheDocument();
    expect(invoke).toHaveBeenCalledWith("cast_connect", { id: "cast:1" });

    act(() => events.get("cast://event")!({ payload: { type: "lost", session: 3 } }));
    expect(await screen.findByText(/Lost the connection to Living room/)).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Play on this computer" })).toBeInTheDocument();
  });
});
