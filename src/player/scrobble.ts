import { api, type Track } from "../lib/api";
import { currentTrack } from "../lib/queue";
import type { createPlayer } from "./store";

type Player = ReturnType<typeof createPlayer>;

/** Tells the scrobbler what starts playing. Listens themselves go out with the history. */
export function connectScrobble({ usePlayer }: Player, tell: (track: Track) => Promise<void> = api.nowPlaying) {
  let told: string | undefined;
  usePlayer.subscribe((state) => {
    const track = currentTrack(state.queue);
    if (!track || state.status !== "playing" || track.videoId === told) return;
    told = track.videoId;
    // Offline or not set up, there is nothing to do about it.
    void tell(track).catch(() => {});
  });
}
