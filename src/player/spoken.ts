/** Remembers how far each episode and chapter was heard. */
import type { Track } from "../lib/api";
import { isSpoken, setHeard, type Heard } from "../lib/shows";

/** Seconds heard between two notes of where it is. */
const EVERY_SEC = 10;

export function createBookmark(write: (id: string, heard: Heard) => unknown = setHeard) {
  let now: { id: string; at: number; written: number } | null = null;

  /** Writes what was not yet: on a pause, and when another Track comes. */
  const flush = () => {
    if (!now || now.at === now.written) return;
    now.written = now.at;
    void write(now.id, { positionSec: now.at, played: false });
  };

  return {
    flush,
    tick(track: Track, position: number) {
      if (now?.id !== track.videoId) {
        flush();
        now = isSpoken(track.videoId) ? { id: track.videoId, at: position, written: position } : null;
        return;
      }
      now.at = position;
      if (Math.abs(now.at - now.written) >= EVERY_SEC) flush();
    },
    finished(track: Track) {
      now = null;
      if (isSpoken(track.videoId)) void write(track.videoId, { positionSec: 0, played: true });
    },
  };
}
