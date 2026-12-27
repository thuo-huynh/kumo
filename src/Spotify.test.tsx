import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { cleanup, fireEvent, render, screen, within } from "@testing-library/react";
import { createMemoryRouter, RouterProvider } from "react-router";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { Providers, routes } from "./App";
import { DEFAULT_SETTINGS } from "./lib/api";
import i18n from "./lib/i18n";
import { usePlayer } from "./player/store";
import { useSettings } from "./stores/settings";

const invoke = vi.hoisted(() => vi.fn());
vi.mock("@tauri-apps/api/core", () => ({ invoke, isTauri: () => false, convertFileSrc: (p: string) => p }));
vi.mock("@tauri-apps/api/event", () => ({ listen: async () => () => {} }));

const idle = { running: false, syncedAt: null, error: null, skipped: [] };
const out = { supported: true, signedIn: false, name: "", sync: idle };
const signedIn = { supported: true, signedIn: true, name: "Ana", sync: idle };
const running = { ...signedIn, sync: { ...idle, running: true } };
let replies: Record<string, unknown>;

beforeEach(async () => {
  replies = {
    library_liked_list: [],
    library_playlists_list: [],
    history_private_get: false,
    spotify_status: out,
  };
  invoke.mockReset().mockImplementation(async (command: string, args: unknown) => {
    const reply = replies[command] ?? null;
    if (typeof reply === "function") return reply(args);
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
}

const called = (command: string) => invoke.mock.calls.filter(([c]) => c === command).map(([, args]) => args);
const button = (name: string) => screen.findByRole("button", { name });
const refuse = (code: string) => new Error("", { cause: { code, message: "" } });

describe("The Spotify account", () => {
  it("signs in on Spotify's page and syncs by itself", async () => {
    replies.spotify_sign_in = running;
    replies.spotify_status = out;
    open("/library/import");
    fireEvent.click(await button("Sign in to Spotify"));
    await screen.findByText("Connected as Ana");
    await screen.findByText("Reading the Spotify library…");
    expect(await button("Sync now")).toBeDisabled();
    expect(called("spotify_sync")).toHaveLength(0);
    replies.spotify_status = { ...signedIn, sync: { ...idle, syncedAt: Date.now(), skipped: ["Closed"] } };
    await screen.findByText(/^Synced at/, {}, { timeout: 4000 });
    await screen.findByText("Spotify would not give: Closed");
    replies.spotify_sync = running;
    fireEvent.click(await button("Sync now"));
    await screen.findByText("Reading the Spotify library…");
    replies.spotify_sign_out = out;
    fireEvent.click(await button("Sign out of Spotify"));
    await button("Sign in to Spotify");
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

  it("shows the library on Home at once, and looks a song up only when it is played", async () => {
    const song = (id: string, title: string) => ({ videoId: id, title, artists: ["Ana"], durationSec: 100 });
    const [rain, gone, tide] = ["Rain", "Gone", "Tide"].map((title) => song(`spotify:track:${title}`, title));
    replies.catalog_home = [{ title: "Charts", items: [{ type: "artist", channelId: "UC1", name: "Bo" }] }];
    replies.library_playlists_list = [
      { id: "liked", name: "Liked Songs", isLiked: true, trackCount: 3 },
      { id: "p", name: "Road", isLiked: false, trackCount: 3, thumbnailUrl: "https://i.scdn.co/image/1" },
    ];
    replies.library_saved_albums_list = [
      { browseId: "spotify:album:1", title: "Tides", artists: ["Ana"], kind: "album" },
    ];
    replies.library_playlist_get = {
      playlist: { id: "p", name: "Road", isLiked: false, trackCount: 3 },
      tracks: [rain, gone, tide],
    };
    replies.spotify_find = ({ id }: { id: string }) => {
      if (id === gone.videoId) throw { code: "not_found", message: "" };
      return song(`yt-${id.split(":")[2]}`, "Found");
    };
    replies.stream_resolve = { url: "u", mimeType: "audio/webm" };
    open("/");
    await screen.findByRole("heading", { name: "Your playlists" });
    await screen.findByRole("heading", { name: "Charts" });
    const shelf = screen.getByRole("heading", { name: "Your playlists" }).closest("section")!;
    fireEvent.click(within(shelf).getByRole("link", { name: /Road/ }));
    await screen.findByText("Tide");
    expect(called("spotify_find")).toEqual([]);

    fireEvent.click(screen.getByText("Gone"));
    await screen.findByText("YouTube Music does not have “Gone”.");
    // Passed over, and the next one plays by the id it has now.
    await vi.waitFor(() => expect(called("stream_resolve")).toEqual([{ videoId: "yt-Tide", fresh: false }]));
    const queue = usePlayer.getState().queue.items.map((t) => t.videoId);
    expect(queue).toEqual([rain.videoId, gone.videoId, "yt-Tide"]);
  });

  it("finds an album when it is opened", async () => {
    replies.spotify_find = { videoId: "MPRE1", title: "Tides", artists: ["Ana"], durationSec: 0 };
    replies.catalog_album = {
      album: { browseId: "MPRE1", title: "Tides", artists: ["Ana"], kind: "album" },
      tracks: [],
    };
    open("/album/spotify:album:1");
    await screen.findByRole("heading", { name: "Tides" });
    expect(called("catalog_album")).toEqual([{ browseId: "MPRE1" }]);
  });

  it("asks to sign in again when Spotify ended the session", async () => {
    replies.spotify_status = { ...out, sync: { ...idle, error: "signed_out" } };
    open("/library/import");
    await screen.findByText("Spotify did not take this session. Sign in again.");
    await button("Sign in to Spotify");
  });
});
