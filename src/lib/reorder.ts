/** Orders Tracks so that each mixes well into the next: near key, near tempo. */
import type { Track } from "./api";

export interface Tone {
  videoId: string;
  bpm: number | null;
  /** 0 to 11 are C to B major, 12 to 23 C to B minor. */
  key: number | null;
}

const NOTES = ["C", "C♯", "D", "E♭", "E", "F", "F♯", "G", "A♭", "A", "B♭", "B"];

/** The place on the Camelot wheel: keys next to each other sound well together. */
function camelot(key: number) {
  const minor = key >= 12;
  return { number: ((key * 7 + (minor ? 4 : 7)) % 12) + 1, minor };
}

export function keyName(key: number) {
  const { number, minor } = camelot(key);
  return `${number}${minor ? "A" : "B"} · ${NOTES[key % 12]}${minor ? "m" : ""}`;
}

/** A tempo difference of this much costs as much as one step on the wheel. */
const TEMPO_STEP = 0.04;
/** What an unknown key or tempo costs: neither a good nor a bad match. */
const UNKNOWN = 2;

function cost(a: Tone, b: Tone) {
  let keys = UNKNOWN;
  if (a.key !== null && b.key !== null) {
    const [x, y] = [camelot(a.key), camelot(b.key)];
    const apart = Math.abs(x.number - y.number);
    keys = Math.min(apart, 12 - apart) + (x.minor === y.minor ? 0 : 1);
  }
  let tempo = UNKNOWN;
  if (a.bpm !== null && b.bpm !== null) {
    // Half and double time are the same pulse.
    const octaves = Math.log2(b.bpm / a.bpm);
    tempo = (2 ** Math.abs(octaves - Math.round(octaves)) - 1) / TEMPO_STEP;
  }
  return keys + tempo;
}

/**
 * The Tracks in a smoother order, starting from the first analysed one, each followed by
 * the closest left. Those with neither key nor tempo keep their order, at the end.
 */
export function smartOrder(tracks: Track[], tones: Tone[]): Track[] {
  const known = new Map(tones.filter((t) => t.bpm !== null || t.key !== null).map((t) => [t.videoId, t]));
  const left = tracks.filter((t) => known.has(t.videoId));
  const rest = tracks.filter((t) => !known.has(t.videoId));
  const ordered = left.splice(0, 1);
  while (left.length) {
    const last = known.get(ordered[ordered.length - 1].videoId)!;
    let best = 0;
    for (let i = 1; i < left.length; i++) {
      if (cost(last, known.get(left[i].videoId)!) < cost(last, known.get(left[best].videoId)!)) best = i;
    }
    ordered.push(...left.splice(best, 1));
  }
  return [...ordered, ...rest];
}

/** `tracks` put back the way `before` had them; ones added since stay at the end. */
export function asBefore(tracks: Track[], before: Track[]): Track[] {
  const rank = new Map(before.map((t, i) => [t.videoId, i]));
  const of = (t: Track) => rank.get(t.videoId) ?? before.length;
  return [...tracks].sort((a, b) => of(a) - of(b));
}
