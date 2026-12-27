import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { act, cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { createMemoryRouter, RouterProvider } from "react-router";
import { afterEach, beforeEach, expect, it, vi } from "vitest";
import { Providers, routes } from "./App";
import { DEFAULT_SETTINGS } from "./lib/api";
import i18n from "./lib/i18n";
import { emptyQueue } from "./lib/queue";
import type { Station } from "./lib/stations";
import { SwitchableEngine } from "./player/switch";
import { usePlayer, useProgress } from "./player/store";
import { useSettings } from "./stores/settings";
import { useUi } from "./stores/ui";

const invoke = vi.hoisted(() => vi.fn());
vi.mock("@tauri-apps/api/core", () => ({ invoke, isTauri: () => false, convertFileSrc: (p: string) => p }));
vi.mock("@tauri-apps/api/event", () => ({ listen: async () => () => {} }));

const station = (n: number): Station => ({
  id: `radio:${n}`,
  name: `Station ${n}`,
  url: `http://${n}.example/mp3`,
  country: "VN",
  tags: ["jazz"],
  codec: "MP3",
  bitrate: 128,
  coverUrl: null,
});
let replies: Record<string, unknown>;
const called = (command: string) => invoke.mock.calls.filter(([c]) => c === command).map(([, args]) => args);
const button = (name: string | RegExp) => screen.findByRole("button", { name });

beforeEach(async () => {
  replies = {
    library_playlists_list: [],
    library_liked_list: [],
    downloads_list: [],
    downloads_offline: [],
    downloads_lists: [],
    station_favourites: [],
    station_countries: [{ code: "VN", name: "Viet Nam" }],
    station_search: [station(1), station(2)],
    region: "VN",
    station_on_air: "Ana - Late",
    stream_resolve: { url: "http://1.example/mp3#live", mimeType: "audio/mp3" },
  };
  invoke.mockReset().mockImplementation(async (command: string, args: unknown) => {
    const reply = replies[command];
    if (reply instanceof Error) throw { code: "stream", message: "gone" };
    return typeof reply === "function" ? reply(args) : reply;
  });
  vi.spyOn(SwitchableEngine.prototype, "load").mockImplementation(() => {});
  vi.spyOn(SwitchableEngine.prototype, "play").mockResolvedValue();
  usePlayer.setState({ queue: emptyQueue(), status: "idle", error: null, stream: null });
  useUi.setState({ toasts: [], nowPlaying: false, palette: false, mini: null, queueOpen: false });
  useSettings.setState({ ...DEFAULT_SETTINGS, language: "en", welcomed: true, playbackSpeed: 150 });
  await i18n.changeLanguage("en");
});
afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
});

function open() {
  const router = createMemoryRouter(routes, { initialEntries: ["/stations"] });
  const client = new QueryClient({ defaultOptions: { queries: { retry: false } } });
  render(
    <QueryClientProvider client={client}>
      <Providers>
        <RouterProvider router={router} />
      </Providers>
    </QueryClientProvider>,
  );
}

it("finds stations by name, genre and country, and keeps favourites", async () => {
  open();
  await screen.findByText(/^No favourite stations yet\./);
  replies.station_favourites = [station(2)];
  fireEvent.click((await screen.findAllByRole("button", { name: "Add Station 2 to favourite stations" }))[0]);
  const favourites = within(await screen.findByRole("region", { name: "Favourite stations" }));
  expect(await favourites.findByText("Station 2")).toBeTruthy();
  expect(called("station_save")).toEqual([{ station: station(2), saved: true }]);

  fireEvent.change(screen.getByRole("searchbox"), { target: { value: " bay " } });
  fireEvent.change(screen.getByRole("textbox", { name: /Genre/ }), { target: { value: "Jazz" } });
  fireEvent.click(await button("Search"));
  fireEvent.change(await screen.findByRole("combobox", { name: "Country" }), { target: { value: "VN" } });
  fireEvent.click(await button("Next page"));
  await waitFor(() =>
    expect(called("station_search").at(-1)).toEqual({ name: "bay", tag: "jazz", country: "VN", order: "clicks", page: 1 }),
  );
});

it("plays what is sent now: no seeking, normal speed, and the song on the air", async () => {
  const load = vi.mocked(SwitchableEngine.prototype.load);
  const seek = vi.spyOn(SwitchableEngine.prototype, "seek");
  const speed = vi.spyOn(SwitchableEngine.prototype, "setSpeed");
  open();
  fireEvent.click((await screen.findAllByRole("button", { name: "Play Station 1" }))[0]);
  await waitFor(() => expect(load).toHaveBeenCalledWith("http://1.example/mp3#live"));
  expect(speed).toHaveBeenLastCalledWith(1);
  act(() => usePlayer.setState({ status: "playing" }));
  const bar = within(screen.getByRole("contentinfo"));
  expect(await bar.findByText("Ana - Late")).toBeTruthy();
  expect(bar.getByText("Station 1")).toBeTruthy();
  expect(bar.getByText("Live")).toBeTruthy();
  expect(bar.queryByRole("slider", { name: "Seek" })).toBeNull();
  expect(bar.queryByRole("button", { name: "Like" })).toBeNull();
  act(() => usePlayer.getState().seek(30));
  expect(seek).not.toHaveBeenCalled();

  // Pressing Play again joins what is sent by then.
  act(() => useProgress.setState({ positionSec: 90 }));
  fireEvent.click(bar.getByRole("button", { name: "Pause" }));
  expect(usePlayer.getState().status).toBe("paused");
  await waitFor(() => expect(bar.queryByText("Ana - Late")).toBeNull());
  fireEvent.click(bar.getByRole("button", { name: "Play" }));
  await waitFor(() => expect(load).toHaveBeenCalledTimes(2));
  expect(seek).not.toHaveBeenCalled();
});

it("says that a station is off the air", async () => {
  replies.stream_resolve = new Error();
  open();
  fireEvent.click((await screen.findAllByRole("button", { name: "Play Station 1" }))[0]);
  const bar = within(screen.getByRole("contentinfo"));
  expect((await bar.findByRole("alert")).textContent).toMatch(/not on the air/);
});

const asked = (command: string, at = -1) => called(command).at(at) as Record<string, unknown>;
const regionOf = async (name: string) => within(await screen.findByRole("region", { name }));

it("opens with the popular ones of the user's country, and each list on its own", async () => {
  replies.station_search = ({ country, order }: { country: string; order: string }) => {
    if (order === "votes") throw { code: "network", message: "" };
    return Array.from({ length: 12 }, (_, i) => station(country ? i : 100 + i));
  };
  open();
  const local = await regionOf("Popular in Vietnam");
  expect(await local.findAllByRole("listitem")).toHaveLength(10);
  expect(called("station_search")).toContainEqual({ name: "", tag: "", country: "VN", order: "clicks", page: 0 });
  // One that fails leaves the others alone.
  expect(await (await regionOf("Most voted for")).findByRole("button", { name: "Retry" })).toBeTruthy();
  expect(await (await regionOf("Playing most now")).findByText("Station 100")).toBeTruthy();

  fireEvent.change(local.getByRole("combobox", { name: "Country of the popular lists" }), { target: { value: "FR" } });
  const french = await regionOf("Popular in France");
  expect(useSettings.getState().country).toBe("FR");
  fireEvent.click(french.getByRole("button", { name: "See all Popular in France" }));
  await screen.findByRole("button", { name: "Next page" });
  expect((await regionOf("Popular in France")).getAllByRole("listitem")).toHaveLength(12);
  fireEvent.click(await button("Next page"));
  await waitFor(() => expect(asked("station_search")).toEqual({ name: "", tag: "", country: "FR", order: "clicks", page: 1 }));
  fireEvent.click(await button("Back to the overview"));
  await regionOf("Playing most now");
});

it("finds a genre with one press", async () => {
  open();
  const genres = within(await screen.findByRole("group", { name: "Genres" }));
  expect(genres.getAllByRole("button")).toHaveLength(18);
  fireEvent.click(genres.getByRole("button", { name: "Hip hop" }));
  await screen.findByRole("region", { name: "Results" });
  expect(asked("station_search")).toEqual({ name: "", tag: "hip hop", country: "", order: "clicks", page: 0 });
  expect(screen.getByRole("textbox", { name: /Genre/ })).toHaveValue("hip hop");
  fireEvent.click(genres.getByRole("button", { name: "Hip hop" }));
  await regionOf("Popular in Vietnam");
});
