import { isTauri } from "@tauri-apps/api/core";
import { getCurrentWindow, ProgressBarStatus } from "@tauri-apps/api/window";
import { currentTrack } from "../lib/queue";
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
      session.setPositionState?.({ duration: durationSec, position: Math.min(positionSec, durationSec) });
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
