import { describe, expect, it } from "vitest";
import {
  addToQueue,
  advance,
  currentTrack,
  emptyQueue,
  enhance,
  removeSuggestions,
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
  videoId: id,
  title: `Track ${id}`,
  artists: ["Artist"],
  durationSec: 180,
});

const tracks = ["a", "b", "c", "d"].map(track);
const titles = (state: ReturnType<typeof emptyQueue>) => state.order.map((i) => state.items[i].videoId);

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
    expect(currentTrack(q)?.videoId).toBe("c");
    expect(titles(q)).toEqual(["a", "b", "c", "d"]);
  });

  it("play next chen ngay sau bai hien tai, add to queue them cuoi", () => {
    let q = playNow(tracks, 1);
    q = playNext(q, track("x"));
    expect(titles(q)).toEqual(["a", "b", "x", "c", "d"]);
    expect(currentTrack(q)?.videoId).toBe("b");
    q = addToQueue(q, track("y"));
    expect(titles(q)).toEqual(["a", "b", "x", "c", "d", "y"]);
  });

  it("shuffle giu bai hien tai, khong mat bai, tat thi tro ve thu tu goc", () => {
    const q0 = playNow(tracks, 2);
    const q1 = toggleShuffle(q0, seededRng());
    expect(q1.shuffle).toBe(true);
    expect(currentTrack(q1)?.videoId).toBe("c");
    expect([...titles(q1)].sort()).toEqual(["a", "b", "c", "d"]);
    expect(q1.items.map((t) => t.videoId)).toEqual(["a", "b", "c", "d"]);
    const q2 = toggleShuffle(q1);
    expect(q2.shuffle).toBe(false);
    expect(titles(q2)).toEqual(["a", "b", "c", "d"]);
    expect(currentTrack(q2)?.videoId).toBe("c");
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
    expect(currentTrack(advance(q))?.videoId).toBe("a");
  });

  it("previous va removeAt cap nhat vi tri dung", () => {
    let q = playNow(tracks, 2);
    q = previous(q);
    expect(currentTrack(q)?.videoId).toBe("b");
    q = removeAt(q, 0);
    expect(currentTrack(q)?.videoId).toBe("b");
    expect(titles(q)).toEqual(["b", "c", "d"]);
  });

  it("queue rong an toan", () => {
    const q = emptyQueue();
    expect(currentTrack(q)).toBeNull();
    expect(advance(q)).toBe(q);
    expect(toggleShuffle(q).shuffle).toBe(true);
  });

  it("removed track does not come back after shuffle on and off", () => {
    let q = removeAt(playNow(tracks, 0), 2);
    q = toggleShuffle(toggleShuffle(q, seededRng()));
    expect(titles(q)).toEqual(["a", "b", "d"]);
    expect(q.items).toHaveLength(3);
  });

  it("playing a new list keeps shuffle and repeat", () => {
    const q = playNow(tracks, 2, { shuffle: true, repeat: "all" }, seededRng());
    expect(q.shuffle).toBe(true);
    expect(q.repeat).toBe("all");
    expect(currentTrack(q)?.videoId).toBe("c");
    expect([...titles(q)].sort()).toEqual(["a", "b", "c", "d"]);
  });

  it("play next keeps its place in the original order", () => {
    const q = playNext(toggleShuffle(playNow(tracks, 1), seededRng()), track("x"));
    expect(titles(q)[1]).toBe("x");
    expect(titles(toggleShuffle(q))).toEqual(["a", "b", "x", "c", "d"]);
  });

  it("removing before, at and after the current track", () => {
    expect(currentTrack(removeAt(playNow(tracks, 2), 0))?.videoId).toBe("c");
    expect(currentTrack(removeAt(playNow(tracks, 2), 2))?.videoId).toBe("d");
    expect(currentTrack(removeAt(playNow(tracks, 2), 3))?.videoId).toBe("c");
    expect(currentTrack(removeAt(playNow(tracks, 3), 3))?.videoId).toBe("c");
    expect(currentTrack(removeAt(playNow([track("a")]), 0))).toBeNull();
  });
});

describe("suggestions", () => {
  it("leave a shuffled Queue in the order it had, and unshuffled in the original one", () => {
    const shuffled = toggleShuffle(playNow(tracks, 1), seededRng());
    const enhanced = enhance(shuffled, [track("x"), track("y")]);
    expect(titles(enhanced)).toHaveLength(6);
    expect(currentTrack(enhanced)?.videoId).toBe("b");
    expect(titles(removeSuggestions(enhanced))).toEqual(titles(shuffled));
    expect(titles(removeSuggestions(toggleShuffle(enhanced)))).toEqual(["a", "b", "c", "d"]);
  });

  it("keep the one that is playing until it is left", () => {
    const enhanced = enhance(playNow(tracks, 3), [track("x")]);
    const playing = next(enhanced);
    expect(currentTrack(playing)?.videoId).toBe("x");
    expect(titles(removeSuggestions(playing))).toEqual(["a", "b", "c", "d", "x"]);
  });
});
