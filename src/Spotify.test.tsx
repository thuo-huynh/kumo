import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { createMemoryRouter, RouterProvider } from "react-router";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { Providers, routes } from "./App";
import { DEFAULT_SETTINGS } from "./lib/api";
import i18n from "./lib/i18n";
import { useSettings } from "./stores/settings";

const invoke = vi.hoisted(() => vi.fn());
vi.mock("@tauri-apps/api/core", () => ({ invoke, isTauri: () => false, convertFileSrc: (p: string) => p }));

const out = { supported: true, signedIn: false, name: "" };
const signedIn = { supported: true, signedIn: true, name: "Ana" };
let replies: Record<string, unknown>;

beforeEach(async () => {
  replies = {
    library_liked_list: [],
    library_playlists_list: [],
    history_private_get: false,
    spotify_status: out,
  };
  invoke.mockReset().mockImplementation(async (command: string) => {
    const reply = replies[command] ?? null;
    if (reply instanceof Error) throw (reply as Error & { cause: unknown }).cause;
    return reply;
  });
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
const button = (name: string) => screen.findByRole("button", { name });
const refuse = (code: string) => new Error("", { cause: { code, message: "" } });

describe("The Spotify account", () => {
  it("signs in on Spotify's page, reads the library and signs out", async () => {
    replies.spotify_sign_in = signedIn;
    const job = {
      id: "s",
      name: "Spotify",
      lists: [{ kind: "liked", name: "", on: true }],
      items: [
        {
          title: "One",
          artists: [],
          durationSec: 0,
          status: "pending",
          candidates: [],
          choice: null,
          places: [{ list: 0, at: 0 }],
        },
      ],
    };
    replies.spotify_sync = { job, skipped: ["Closed"] };
    const router = open("/settings");
    fireEvent.click(await button("Sign in to Spotify"));
    await screen.findByText("Connected as Ana");
    replies.import_current = job;
    replies.spotify_status = signedIn;
    fireEvent.click(await button("Sync library"));
    await screen.findByText("Matched 0 of 1");
    expect(router.state.location.pathname).toBe("/library/import");
    await screen.findByText("Spotify would not give: Closed");
    replies.spotify_sign_out = out;
    fireEvent.click(await screen.findByRole("button", { name: "Sign out of Spotify", hidden: true }));
    await vi.waitFor(() => expect(called("spotify_sign_out")).toHaveLength(1));
  });

  it("takes a pasted cookie, and does not leave it in the field", async () => {
    open("/library/import");
    const field = await screen.findByLabelText<HTMLInputElement>("sp_dc cookie");
    expect(field.type).toBe("password");
    fireEvent.change(field, { target: { value: "x" } });
    replies.spotify_use_cookie = refuse("invalid_input");
    fireEvent.submit(field.form!);
    await screen.findByText("This is not an sp_dc cookie.");
    replies.spotify_use_cookie = signedIn;
    fireEvent.submit(field.form!);
    await screen.findByText("Connected as Ana");
    expect(called("spotify_use_cookie")).toEqual([{ cookie: "x" }, { cookie: "x" }]);
    replies.spotify_sign_out = out;
    fireEvent.click(await button("Sign out of Spotify"));
    expect((await screen.findByLabelText<HTMLInputElement>("sp_dc cookie")).value).toBe("");
  });

  it("asks to sign in again when Spotify ended the session", async () => {
    replies.spotify_status = signedIn;
    replies.spotify_sync = refuse("signed_out");
    open("/library/import");
    const sync = await button("Sync library");
    replies.spotify_status = out;
    fireEvent.click(sync);
    await screen.findByText("Spotify did not take this session. Sign in again.");
    await button("Sign in to Spotify");
  });
});
