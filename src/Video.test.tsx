import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { act, cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { createMemoryRouter, RouterProvider } from "react-router";
import { afterEach, beforeEach, expect, it, vi } from "vitest";
import { Providers, routes } from "./App";
import { DEFAULT_SETTINGS, type Track } from "./lib/api";
import i18n from "./lib/i18n";
import { emptyQueue } from "./lib/queue";
import { useVideo } from "./lib/video";
import { SwitchableEngine } from "./player/switch";
import { usePlayer, useProgress } from "./player/store";
import { useSettings } from "./stores/settings";
import { useUi } from "./stores/ui";

const invoke = vi.hoisted(() => vi.fn());
vi.mock("@tauri-apps/api/core", () => ({ invoke, isTauri: () => false, convertFileSrc: (p: string) => p }));
vi.mock("@tauri-apps/api/event", () => ({ listen: async () => () => {} }));

const track = (videoId: string, durationSec = 200): Track => ({
  videoId,
  title: videoId,
  artists: ["Ana"],
  durationSec,
});
let replies: Record<string, unknown>;
const called = (command: string) => invoke.mock.calls.filter(([c]) => c === command).map(([, args]) => args);
const button = (name: string | RegExp) => screen.findByRole("button", { name });
const picture = () => document.querySelector("video");
let position = 0;
let load: ReturnType<typeof vi.spyOn>;

beforeEach(async () => {
  replies = {
    library_playlists_list: [],
    library_liked_list: [],
    downloads_list: [],
    downloads_offline: [],
    downloads_lists: [],
    video_has_picture: true,
    video_stream: { url: "https://v.example/1", mimeType: "video/mp4" },
    video_find: { sure: null, others: [] },
  };
  invoke.mockReset().mockImplementation(async (command: string, args: { videoId?: string }) => {
    if (command === "stream_resolve") return { url: `https://a.example/${args.videoId}`, mimeType: "audio/webm" };
    return replies[command];
  });
  position = 0;
  load = vi.spyOn(SwitchableEngine.prototype, "load").mockImplementation(() => {});
  vi.spyOn(SwitchableEngine.prototype, "play").mockResolvedValue();
  vi.spyOn(SwitchableEngine.prototype, "seek").mockImplementation((to) => void (position = to));
  vi.spyOn(SwitchableEngine.prototype, "getPosition").mockImplementation(() => position);
  vi.spyOn(HTMLMediaElement.prototype, "load").mockImplementation(() => {});
  vi.spyOn(HTMLMediaElement.prototype, "pause").mockImplementation(() => {});
  vi.spyOn(HTMLMediaElement.prototype, "play").mockResolvedValue();
  usePlayer.setState({ queue: emptyQueue(), status: "idle", error: null, stream: null });
  useUi.setState({ toasts: [], nowPlaying: false, palette: false, mini: null, queueOpen: false });
  useVideo.setState({ on: false, askedFor: null, instead: null });
  useSettings.setState({ ...DEFAULT_SETTINGS, language: "en", welcomed: true });
  await i18n.changeLanguage("en");
});
afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
});

const openTab = async (name: string) => fireEvent.mouseDown(await screen.findByRole("tab", { name }), { button: 0 });

async function watch(song = track("a")) {
  const client = new QueryClient({ defaultOptions: { queries: { retry: false } } });
  render(
    <QueryClientProvider client={client}>
      <Providers>
        <RouterProvider router={createMemoryRouter(routes, { initialEntries: ["/podcasts"] })} />
      </Providers>
    </QueryClientProvider>,
  );
  await act(async () => {
    usePlayer.getState().playQueue([song, track("b")]);
    useUi.setState({ nowPlaying: true });
  });
  await waitFor(() => expect(load).toHaveBeenCalledTimes(1));
  act(() => usePlayer.setState({ status: "playing" }));
  await openTab("Video");
}

it("shows the picture beside the sound, which is never touched", async () => {
  await watch();
  await waitFor(() => expect(picture()?.getAttribute("src")).toBe("https://v.example/1"));
  const video = picture()!;
  Object.defineProperty(video, "readyState", { value: 4 });
  position = 42;
  act(() => useProgress.setState({ positionSec: 42 }));
  expect(video.currentTime).toBe(42);
  // A little behind: it runs faster until it has caught up.
  video.currentTime = 41.9;
  act(() => useProgress.setState({ positionSec: 42.01 }));
  expect(video.playbackRate).toBeCloseTo(1.05);
  // Stopped: it stands where the sound does.
  position = 50;
  act(() => usePlayer.setState({ status: "paused" }));
  expect(video.currentTime).toBe(50);

  await openTab("Lyrics");
  expect(picture()).toBeNull();
  expect(video.hasAttribute("src")).toBe(false);
  expect(load).toHaveBeenCalledTimes(1);
});

it("lets go of the picture while the window is hidden", async () => {
  await watch();
  await waitFor(() => expect(picture()).not.toBeNull());
  const hidden = vi.spyOn(document, "hidden", "get").mockReturnValue(true);
  act(() => void document.dispatchEvent(new Event("visibilitychange")));
  expect(picture()).toBeNull();
  hidden.mockReturnValue(false);
  act(() => void document.dispatchEvent(new Event("visibilitychange")));
  expect(picture()).not.toBeNull();
});

it("asks once for a new address, then leaves just the sound", async () => {
  await watch();
  await waitFor(() => expect(picture()?.hasAttribute("src")).toBe(true));
  replies.video_stream = { url: "https://v.example/2", mimeType: "video/mp4" };
  fireEvent.error(picture()!);
  await waitFor(() => expect(picture()?.getAttribute("src")).toBe("https://v.example/2"));
  expect(called("video_stream").map((a) => a.fresh)).toEqual([false, true]);
  fireEvent.error(picture()!);
  expect(await screen.findByText(/The sound goes on/)).toBeTruthy();
  expect(usePlayer.getState().status).toBe("playing");
});

it("changes to the official music video of a song that is only audio, and back", async () => {
  replies.video_has_picture = false;
  replies.video_find = { sure: track("mv", 240), others: [] };
  await watch();
  await waitFor(() => expect(load).toHaveBeenLastCalledWith("https://a.example/mv"));
  await waitFor(() => expect(called("video_stream")).toEqual([{ videoId: "mv", fresh: false }]));
  fireEvent.click(await button("Back to the audio version"));
  await waitFor(() => expect(load).toHaveBeenLastCalledWith("https://a.example/a"));
  // It does not change again by itself.
  await button("Watch the music video");
  expect(load).toHaveBeenCalledTimes(3);
});

it("goes back at once after hiding and showing the music video", async () => {
  replies.video_has_picture = false;
  replies.video_find = { sure: track("mv", 240), others: [] };
  await watch();
  await waitFor(() => expect(load).toHaveBeenLastCalledWith("https://a.example/mv"));
  await openTab("Lyrics");
  await openTab("Video");
  fireEvent.click(await button("Back to the audio version"));
  await waitFor(() => expect(load).toHaveBeenLastCalledWith("https://a.example/a"));
  await button("Watch the music video");
  expect(load).toHaveBeenCalledTimes(3);
});

it("plays the song itself when it is played again without pictures", async () => {
  replies.video_has_picture = false;
  replies.video_find = { sure: track("mv", 240), others: [] };
  await watch();
  await waitFor(() => expect(load).toHaveBeenLastCalledWith("https://a.example/mv"));
  await openTab("Lyrics");
  expect(load).toHaveBeenCalledTimes(2);
  await act(async () => usePlayer.getState().playQueue([track("a")]));
  await waitFor(() => expect(load).toHaveBeenLastCalledWith("https://a.example/a"));
});

it("leaves the choice to the user when it is not sure, and only for this song", async () => {
  replies.video_has_picture = false;
  replies.video_find = { sure: null, others: [track("maybe", 201), track("other", 90)] };
  await watch();
  const choice = within(await screen.findByRole("region", { name: /Not sure/ }));
  expect(load).toHaveBeenCalledTimes(1);
  act(() => useProgress.setState({ positionSec: 30 }));
  fireEvent.click(choice.getByRole("button", { name: /maybe/ }));
  await waitFor(() => expect(load).toHaveBeenLastCalledWith("https://a.example/maybe"));
  // The same recording, so it goes on where it was.
  expect(position).toBe(30);
  act(() => usePlayer.getState().next());
  await waitFor(() => expect(load).toHaveBeenLastCalledWith("https://a.example/b"));
  expect(useVideo.getState().instead).toBeNull();
});
