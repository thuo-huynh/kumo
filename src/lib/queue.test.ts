import { describe, expect, it } from "vitest";
import {
  addToQueue,
  advance,
  currentTrack,
  emptyQueue,
  isAtEnd,
  next,
  playNext,
  playNow,
  previous,
  removeAt,
  setRepeat,
  toggleShuffle,
  type Track,
} from "./queue";

const track = (id: string): Track => ({
  id,
  videoId: `vid-${id}`,
  title: `Track ${id}`,
  artist: "Artist",
  durationSec: 180,
});

const tracks = ["a", "b", "c", "d"].map(track);
const titles = (state: ReturnType<typeof emptyQueue>) => state.order.map((i) => state.items[i].id);

// RNG deterministic de test shuffle on dinh.
const seededRng = () => {
  let seed = 42;
  return () => {
    seed = (seed * 1664525 + 1013904223) % 4294967296;
    return seed / 4294967296;
  };
};

describe("queue", () => {
  it("bat dau tu bai duoc chon", () => {
    const q = playNow(tracks, 2);
    expect(currentTrack(q)?.id).toBe("c");
    expect(titles(q)).toEqual(["a", "b", "c", "d"]);
  });

  it("play next chen ngay sau bai hien tai, add to queue them cuoi", () => {
    let q = playNow(tracks, 1);
    q = playNext(q, track("x"));
    expect(titles(q)).toEqual(["a", "b", "x", "c", "d"]);
    expect(currentTrack(q)?.id).toBe("b");
    q = addToQueue(q, track("y"));
    expect(titles(q)).toEqual(["a", "b", "x", "c", "d", "y"]);
  });

  it("shuffle giu bai hien tai, khong mat bai, tat thi tro ve thu tu goc", () => {
    const q0 = playNow(tracks, 2);
    const q1 = toggleShuffle(q0, seededRng());
    expect(q1.shuffle).toBe(true);
    expect(currentTrack(q1)?.id).toBe("c");
    expect([...titles(q1)].sort()).toEqual(["a", "b", "c", "d"]);
    expect(q1.items.map((t) => t.id)).toEqual(["a", "b", "c", "d"]);
    const q2 = toggleShuffle(q1);
    expect(q2.shuffle).toBe(false);
    expect(titles(q2)).toEqual(["a", "b", "c", "d"]);
    expect(currentTrack(q2)?.id).toBe("c");
  });

  it("next thu cong va advance tu dong khac nhau o cuoi queue", () => {
    let q = playNow(tracks, 3);
    expect(isAtEnd(q)).toBe(true);
    expect(advance(q).position).toBe(3);
    q = setRepeat(q, "all");
    expect(advance(q).position).toBe(0);
    expect(next(q).position).toBe(0);
    expect(isAtEnd(q)).toBe(false);
  });

  it("repeat one giu nguyen bai hien tai khi bai ket thuc", () => {
    const q = setRepeat(playNow(tracks, 0), "one");
    expect(currentTrack(advance(q))?.id).toBe("a");
  });

  it("previous va removeAt cap nhat vi tri dung", () => {
    let q = playNow(tracks, 2);
    q = previous(q);
    expect(currentTrack(q)?.id).toBe("b");
    q = removeAt(q, 0);
    expect(currentTrack(q)?.id).toBe("b");
    expect(titles(q)).toEqual(["b", "c", "d"]);
  });

  it("queue rong an toan", () => {
    const q = emptyQueue();
    expect(currentTrack(q)).toBeNull();
    expect(advance(q)).toBe(q);
    expect(toggleShuffle(q).shuffle).toBe(true);
  });
});
