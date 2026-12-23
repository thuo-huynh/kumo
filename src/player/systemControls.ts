import { api, type NowPlayingInfo } from "../lib/api";
import { currentTrack } from "../lib/queue";
import { shownTrack, useOnAir } from "../lib/stations";
import { useSettings } from "../stores/settings";
import { speedPlayed } from "./cast";
import type { createPlayer } from "./store";

type Player = ReturnType<typeof createPlayer>;

/** How stale the flyout's position may get; it counts on by itself in between. */
const EVERY_SEC = 5;

/**
 * Media keys and the Windows media flyout, for both engines. The WebView's own are turned
 * off (`WEBVIEW_ARGS` in lib.rs), as Windows would name msedgewebview2.exe as the source.
 */
export function connectSystemControls(
  { usePlayer, useProgress }: Player,
  send = api.mediaControls,
) {
  let last = "";
  let shown = false;
  /** One call at a time, so an older state never lands on a newer one. */
  let queue: Promise<unknown> = Promise.resolve();
  const push = (now: NowPlayingInfo | null) => {
    queue = queue.then(() => send(now)).catch(() => {});
  };

  const update = () => {
    const { status, queue: tracks } = usePlayer.getState();
    const track = shownTrack(currentTrack(tracks));
    if (!track) {
      if (shown) push(null);
      shown = false;
      last = "";
      return;
    }
    const { positionSec, durationSec } = useProgress.getState();
    const playing = status === "playing" || status === "loading";
    const speed = speedPlayed();
    const key = `${track.videoId} ${track.title} ${playing} ${speed} ${Math.round(durationSec)} ${Math.floor(positionSec / EVERY_SEC)}`;
    if (key === last) return;
    last = key;
    shown = true;
    push({
      title: track.title,
      artists: track.artists.join(", "),
      album: track.album?.title ?? "",
      coverUrl: track.thumbnailUrl,
      playing,
      position: positionSec,
      duration: durationSec,
      speed,
    });
  };
  usePlayer.subscribe(update);
  useProgress.subscribe(update);
  useSettings.subscribe(update);
  useOnAir.subscribe(update);
}
