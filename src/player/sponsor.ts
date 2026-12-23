import { api, type Segment } from "../lib/api";
import { isYoutube } from "../lib/origin";
import { playedFor } from "../lib/video";
import { currentTrack } from "../lib/queue";
import { useSettings } from "../stores/settings";
import type { createPlayer } from "./store";

type Player = ReturnType<typeof createPlayer>;

/** Seeks past marked segments. A failed lookup never touches playback. */
export function connectSponsorBlock(
  { usePlayer, useProgress }: Player,
  enabled = () => useSettings.getState().sponsorBlock,
  fetch: (videoId: string) => Promise<Segment[]> = api.sponsorSegments,
) {
  let videoId: string | undefined;
  let segments: Segment[] = [];
  usePlayer.subscribe((state) => {
    const track = currentTrack(state.queue)?.videoId;
    const next = track && playedFor(track);
    if (next === videoId) return;
    videoId = next;
    segments = [];
    if (next && isYoutube(next) && enabled()) {
      fetch(next).then(
        (found) => videoId === next && (segments = found),
        () => {},
      );
    }
  });
  useProgress.subscribe(({ positionSec, durationSec }) => {
    if (!enabled()) return;
    const inside = segments.find((s) => positionSec >= s.start && positionSec < s.end - 0.5);
    if (inside) usePlayer.getState().seek(durationSec ? Math.min(inside.end, durationSec - 0.2) : inside.end);
  });
}
