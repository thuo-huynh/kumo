export interface Track {
  id: string;
  videoId: string;
  title: string;
  artist: string;
  album?: string;
  durationSec: number;
  thumbnail?: string;
}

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

export function playNow(tracks: Track[], startIndex = 0): QueueState {
  const items = [...tracks];
  const order = items.map((_, i) => i);
  return {
    items,
    order,
    position: items.length === 0 ? 0 : Math.min(Math.max(startIndex, 0), items.length - 1),
    shuffle: false,
    repeat: "off",
  };
}

export function playNext(state: QueueState, track: Track): QueueState {
  const items = [...state.items, track];
  const newIndex = items.length - 1;
  const order = [...state.order];
  order.splice(state.position + 1, 0, newIndex);
  return { ...state, items, order };
}

export function addToQueue(state: QueueState, track: Track): QueueState {
  const items = [...state.items, track];
  return { ...state, items, order: [...state.order, items.length - 1] };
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

export function previous(state: QueueState): QueueState {
  if (state.order.length === 0) return state;
  if (state.position > 0) return { ...state, position: state.position - 1 };
  return state;
}

export function removeAt(state: QueueState, orderPosition: number): QueueState {
  if (orderPosition < 0 || orderPosition >= state.order.length) return state;
  const order = state.order.filter((_, i) => i !== orderPosition);
  const position =
    orderPosition < state.position ? state.position - 1 : Math.min(state.position, Math.max(order.length - 1, 0));
  return { ...state, order, position: order.length === 0 ? 0 : position };
}
