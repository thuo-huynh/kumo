import { api, type NowPlayingInfo } from "../lib/api";
import { currentTrack } from "../lib/queue";
import { useSettings } from "../stores/settings";
import type { createPlayer } from "./store";

type Player = ReturnType<typeof createPlayer>;

/** How stale the flyout's position may get; it counts on by itself in between. */
const EVERY_SEC = 5;

/**
 * Media keys and the Windows media flyout for the native engine. The WebView's Media
 * Session (`connectMediaSession`) only works while the WebView is the one playing.
 */
export function connectSystemControls(
  { usePlayer, useProgress }: Player,
  native = () => useSettings.getState().audioEngine === "native",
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
    const track = currentTrack(tracks);
    if (!native() || !track) {
      if (shown) push(null);
      shown = false;
      last = "";
      return;
    }
    const { positionSec, durationSec } = useProgress.getState();
    const playing = status === "playing" || status === "loading";
    const key = `${track.videoId} ${playing} ${Math.round(durationSec)} ${Math.floor(positionSec / EVERY_SEC)}`;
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
    });
  };
  usePlayer.subscribe(update);
  useProgress.subscribe(update);
  useSettings.subscribe(update);
}
