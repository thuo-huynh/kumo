import type { Track } from "./api";

export type { Track };
export type RepeatMode = "off" | "all" | "one";

export interface QueueState {
  /** Thu tu goc; shuffle khong lam thay doi mang nay. */
  items: Track[];
  /** Thu tu phat: cac index vao items. */
  order: number[];
  /** Vi tri hien tai trong order. */
  position: number;
  shuffle: boolean;
  repeat: RepeatMode;
}

export function emptyQueue(): QueueState {
  return { items: [], order: [], position: 0, shuffle: false, repeat: "off" };
}

export function currentTrack(state: QueueState): Track | null {
  const index = state.order[state.position];
  return index === undefined ? null : state.items[index];
}

function shuffleArray<T>(values: T[], rng: () => number): T[] {
  const out = [...values];
  for (let i = out.length - 1; i > 0; i--) {
    const j = Math.floor(rng() * (i + 1));
    [out[i], out[j]] = [out[j], out[i]];
  }
  return out;
}

/** Replaces the Queue. Shuffle and Repeat are Player modes, so they carry over. */
export function playNow(
  tracks: Track[],
  startIndex = 0,
  modes: { shuffle?: boolean; repeat?: RepeatMode } = {},
  rng: () => number = Math.random,
): QueueState {
  const items = [...tracks];
  const state: QueueState = {
    items,
    order: items.map((_, i) => i),
    position: items.length === 0 ? 0 : Math.min(Math.max(startIndex, 0), items.length - 1),
    shuffle: false,
    repeat: modes.repeat ?? "off",
  };
  return modes.shuffle ? toggleShuffle(state, rng) : state;
}

/** Inserted right after `position` in both the play order and the original order. */
function insertAfter(state: QueueState, position: number, track: Track): QueueState {
  const anchor = state.order[position];
  const at = anchor === undefined ? state.items.length : anchor + 1;
  const items = [...state.items.slice(0, at), track, ...state.items.slice(at)];
  const order = state.order.map((i) => (i >= at ? i + 1 : i));
  order.splice(position + 1, 0, at);
  return { ...state, items, order };
}

/** Inserted right after the current Track. */
export function playNext(state: QueueState, track: Track): QueueState {
  return insertAfter(state, state.position, track);
}

/** How many of the user's Tracks come between two suggestions. */
const EVERY = 3;

/** How many suggestions suit what is left to play. */
export function suggestionsWanted(state: QueueState): number {
  return Math.min(20, Math.ceil((state.order.length - 1 - state.position) / EVERY) || EVERY);
}

/** Puts marked suggestions among the upcoming Tracks; those left over go at the end. */
export function enhance(state: QueueState, suggestions: Track[]): QueueState {
  let result = state;
  let position = state.position;
  for (const track of suggestions) {
    position = Math.min(position + EVERY, result.order.length - 1);
    result = insertAfter(result, position, { ...track, suggested: true });
    position += 1;
  }
  return result;
}

export const isEnhanced = (state: QueueState) => state.items.some((t) => t.suggested);

/** Back to the user's own Tracks; a suggestion that is playing stays until it is left. */
export function removeSuggestions(state: QueueState): QueueState {
  let result = state;
  for (let i = state.order.length - 1; i >= 0; i--) {
    if (i !== result.position && result.items[result.order[i]].suggested) result = removeAt(result, i);
  }
  return result;
}

export function addToQueue(state: QueueState, track: Track): QueueState {
  const items = [...state.items, track];
  return { ...state, items, order: [...state.order, items.length - 1] };
}

/** Tracks that go by another id now, each where it was. The same state when none does. */
export function replaceTracks(state: QueueState, now: Record<string, Track>): QueueState {
  if (!state.items.some((t) => now[t.videoId])) return state;
  return { ...state, items: state.items.map((t) => (now[t.videoId] ? { ...t, ...now[t.videoId] } : t)) };
}

export function toggleShuffle(state: QueueState, rng: () => number = Math.random): QueueState {
  if (state.items.length === 0) return { ...state, shuffle: !state.shuffle };
  const currentItem = state.order[state.position];

  if (state.shuffle) {
    // Tat shuffle: tro ve thu tu goc, giu bai dang phat.
    const order = state.items.map((_, i) => i);
    return { ...state, shuffle: false, order, position: currentItem ?? 0 };
  }

  const rest = state.items.map((_, i) => i).filter((i) => i !== currentItem);
  const order = currentItem === undefined ? shuffleArray(rest, rng) : [currentItem, ...shuffleArray(rest, rng)];
  return { ...state, shuffle: true, order, position: 0 };
}

export function setRepeat(state: QueueState, repeat: RepeatMode): QueueState {
  return { ...state, repeat };
}

/** Next thu cong (nguoi dung bam nut); o cuoi queue van quay lai dau neu repeat = all. */
export function next(state: QueueState): QueueState {
  if (state.order.length === 0) return state;
  if (state.position < state.order.length - 1) {
    return { ...state, position: state.position + 1 };
  }
  if (state.repeat === "all") {
    return { ...state, position: 0 };
  }
  return state;
}

/** Next tu dong khi bai ket thuc: repeat one giu nguyen, repeat off dung o cuoi. */
export function advance(state: QueueState): QueueState {
  if (state.order.length === 0) return state;
  if (state.repeat === "one") return state;
  if (state.position < state.order.length - 1) {
    return { ...state, position: state.position + 1 };
  }
  if (state.repeat === "all") {
    return { ...state, position: 0 };
  }
  return { ...state, position: state.order.length - 1 };
}

export function isAtEnd(state: QueueState): boolean {
  return state.order.length === 0 || (state.position >= state.order.length - 1 && state.repeat !== "all");
}

/** Whether `next` is the Track after this one on the same Album, in the Album's order. */
export function runsOn(state: QueueState, next: QueueState): boolean {
  const here = state.order[state.position];
  const there = next.order[next.position];
  const album = (track?: Track) => track?.album && (track.album.browseId ?? track.album.title);
  const same = album(state.items[here]);
  return there === here + 1 && !!same && same === album(next.items[there]);
}

/** The Tracks after the current one, in play order. */
export function upcoming(state: QueueState): Track[] {
  return state.order.slice(state.position + 1).map((i) => state.items[i]);
}

/** Puts the Tracks after the current one in the order of `tracks`; the current stays. */
export function reorderUpcoming(state: QueueState, tracks: Track[]): QueueState {
  const later = state.order.slice(state.position + 1);
  const taken = new Set<number>();
  const found = tracks.flatMap((track) => {
    const index = later.find((i) => !taken.has(i) && state.items[i].videoId === track.videoId);
    if (index === undefined) return [];
    taken.add(index);
    return [index];
  });
  const rest = later.filter((i) => !taken.has(i));
  return { ...state, order: [...state.order.slice(0, state.position + 1), ...found, ...rest] };
}

export function previous(state: QueueState): QueueState {
  if (state.order.length === 0) return state;
  if (state.position > 0) return { ...state, position: state.position - 1 };
  return state;
}

/** Moves a Track to another place in play order; what plays keeps playing. */
export function move(state: QueueState, from: number, to: number): QueueState {
  const item = state.order[from];
  if (item === undefined || from === to || to < 0 || to >= state.order.length) return state;
  const order = state.order.toSpliced(from, 1).toSpliced(to, 0, item);
  return { ...state, order, position: order.indexOf(state.order[state.position]) };
}

/** Undoes `removeAt`: `item` is where the Track was in `items`. What plays keeps playing. */
export function putBack(state: QueueState, track: Track, orderPosition: number, item: number): QueueState {
  const at = Math.min(item, state.items.length);
  const position = Math.min(orderPosition, state.order.length);
  const items = state.items.toSpliced(at, 0, track);
  const order = state.order.map((i) => (i >= at ? i + 1 : i)).toSpliced(position, 0, at);
  const kept = state.order.length > 0 && position <= state.position ? state.position + 1 : state.position;
  return { ...state, items, order, position: kept };
}

export function removeAt(state: QueueState, orderPosition: number): QueueState {
  const removed = state.order[orderPosition];
  if (removed === undefined) return state;
  const items = state.items.filter((_, i) => i !== removed);
  const order = state.order.filter((_, i) => i !== orderPosition).map((i) => (i > removed ? i - 1 : i));
  const position =
    orderPosition < state.position ? state.position - 1 : Math.min(state.position, Math.max(order.length - 1, 0));
  return { ...state, items, order, position };
}
