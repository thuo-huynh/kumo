/** Measures how much of a Track was really heard, for the listening history. */
import type { Track } from "../lib/api";

export interface Play {
  track: Track;
  startedAt: number;
  listenedSec: number;
  finished: boolean;
}

/** A longer jump between two ticks is a seek, not listening. */
const MAX_STEP_SEC = 5;
/** The same rule as the Rust side: past half, or four minutes. */
const counts = (listened: number, duration: number) => listened >= 240 || (duration > 0 && listened * 2 > duration);

export function createListenTracker(record: (play: Play) => void, now: () => number = Date.now) {
  let current: { track: Track; startedAt: number; listened: number; at: number; sent: boolean } | null = null;

  const send = (finished: boolean) => {
    if (!current) return;
    const { track, startedAt, listened } = current;
    record({ track, startedAt, listenedSec: Math.round(listened), finished });
  };

  const end = (finished: boolean) => {
    if (current && current.listened >= 1) send(finished);
    current = null;
  };

  return {
    /** Called while audio is playing. */
    tick(track: Track, position: number, duration: number) {
      if (current?.track.videoId !== track.videoId) {
        end(false);
        const durationSec = track.durationSec || Math.round(duration);
        current = { track: { ...track, durationSec }, startedAt: now(), listened: 0, at: position, sent: false };
        return;
      }
      const step = position - current.at;
      current.at = position;
      if (step <= 0 || step > MAX_STEP_SEC) return;
      current.listened += step;
      // Written as soon as it counts, so quitting mid-Track keeps it.
      if (!current.sent && counts(Math.round(current.listened), current.track.durationSec)) {
        current.sent = true;
        send(false);
      }
    },
    seek(position: number) {
      if (current) current.at = position;
    },
    end,
  };
}
