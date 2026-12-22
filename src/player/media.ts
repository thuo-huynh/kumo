import { isTauri } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { getCurrentWindow, ProgressBarStatus } from "@tauri-apps/api/window";
import { api } from "../lib/api";
import { currentTrack } from "../lib/queue";
import { useSettings } from "../stores/settings";
import { speedOf } from "../lib/speed";
import { elsewhere } from "./cast";
import type { createPlayer } from "./store";

type Player = ReturnType<typeof createPlayer>;

/**
 * Media keys and the Windows media flyout, through the WebView's Media Session.
 * Every control calls a Player action; nothing here owns playback state.
 */
export function connectMediaSession(
  { usePlayer, useProgress }: Player,
  session: MediaSession | undefined = navigator.mediaSession,
) {
  if (!session) return;
  const player = () => usePlayer.getState();
  const playing = () => player().status === "playing" || player().status === "loading";
  const handlers: [MediaSessionAction, MediaSessionActionHandler][] = [
    ["play", () => !playing() && player().toggle()],
    ["pause", () => playing() && player().toggle()],
    ["nexttrack", () => player().next()],
    ["previoustrack", () => player().previous()],
    ["seekto", (details) => details.seekTime !== undefined && player().seek(details.seekTime)],
  ];
  for (const [action, handler] of handlers) {
    try {
      session.setActionHandler(action, handler);
    } catch {
      // An action this WebView does not know.
    }
  }

  let shown: string | undefined;
  usePlayer.subscribe((state) => {
    const track = currentTrack(state.queue);
    if (track?.videoId !== shown) {
      shown = track?.videoId;
      session.metadata = track
        ? new MediaMetadata({
            title: track.title,
            artist: track.artists.join(", "),
            album: track.album?.title ?? "",
            artwork: track.thumbnailUrl ? [{ src: track.thumbnailUrl }] : [],
          })
        : null;
    }
    session.playbackState = !track ? "none" : playing() ? "playing" : "paused";
  });
  useProgress.subscribe(({ positionSec, durationSec }) => {
    if (durationSec > 0)
      session.setPositionState?.({
        duration: durationSec,
        position: Math.min(positionSec, durationSec),
        // A phone or a cast device plays at its own, normal speed.
        playbackRate: elsewhere() ? 1 : speedOf(useSettings.getState().playbackSpeed),
      });
  });
}

/** The taskbar button fills with the Track's progress; written only when the percent changes. */
export function connectTaskbar({ usePlayer, useProgress }: Player) {
  if (!isTauri()) return;
  let last = "";
  const update = () => {
    const { status } = usePlayer.getState();
    const { positionSec, durationSec } = useProgress.getState();
    const bar =
      status === "idle" || !durationSec
        ? { status: ProgressBarStatus.None }
        : {
            status: status === "paused" ? ProgressBarStatus.Paused : ProgressBarStatus.Normal,
            progress: Math.min(100, Math.round((positionSec / durationSec) * 100)),
          };
    const key = JSON.stringify(bar);
    if (key === last) return;
    last = key;
    void getCurrentWindow().setProgressBar(bar);
  };
  usePlayer.subscribe(update);
  useProgress.subscribe(update);
}

/** The buttons under the taskbar thumbnail show Play or Pause to match. */
export function connectTaskbarButtons({ usePlayer }: Player, send = api.playbackState) {
  let last = "";
  usePlayer.subscribe((state) => {
    const playing = state.status === "playing" || state.status === "loading";
    const hasTrack = !!currentTrack(state.queue);
    const key = `${playing} ${hasTrack}`;
    if (key === last) return;
    last = key;
    send(playing, hasTrack)?.catch(() => {});
  });
}

/** Controls from the tray, the taskbar, the media keys and the sound output watcher. */
export function connectTray({ usePlayer }: Player, subscribe: typeof listen | null = isTauri() ? listen : null) {
  if (!subscribe) return;
  void subscribe<string>("player-action", ({ payload }) => {
    if (payload === "toggle") usePlayer.getState().toggle();
    if (payload === "next") usePlayer.getState().next();
    if (payload === "previous") usePlayer.getState().previous();
    const { status } = usePlayer.getState();
    const playing = status === "playing" || status === "loading";
    if (payload === "play" && !playing) usePlayer.getState().toggle();
    // Unplugging this computer's output says nothing about a phone or a cast device.
    const unplugged = payload === "unplugged" && !elsewhere();
    if ((payload === "pause" || unplugged) && playing) usePlayer.getState().toggle();
  });
  // Dragging the position in the media flyout.
  void subscribe<number>("player-seek", ({ payload }) => usePlayer.getState().seek(payload));
}

/** A notification when a different Track starts, if Settings ask for it. */
export function connectNotifications(
  { usePlayer }: Player,
  enabled = () => useSettings.getState().notifyTrackChange,
  notify = api.notifyTrack,
) {
  let announced: string | undefined;
  usePlayer.subscribe((state) => {
    const track = currentTrack(state.queue);
    if (!track || state.status !== "playing" || track.videoId === announced) return;
    announced = track.videoId;
    if (enabled()) notify(track.title, track.artists.join(", "), track.thumbnailUrl).catch(() => {});
  });
}
