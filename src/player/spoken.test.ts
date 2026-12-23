import { beforeEach, expect, it, vi } from "vitest";
import type { Track } from "../lib/api";
import { nextPart, resumeAt, useHeard } from "../lib/shows";
import { createBookmark } from "./spoken";

vi.mock("@tauri-apps/api/core", () => ({ invoke: async () => null, isTauri: () => false }));

const track = (videoId: string): Track => ({ videoId, title: videoId, artists: [], durationSec: 600 });
beforeEach(() => useHeard.setState({}, true));

it("notes the place every ten seconds, on a pause, and when another Track comes", () => {
  const write = vi.fn();
  const mark = createBookmark(write);
  const at = (sec: number) => mark.tick(track("pod:1"), sec);
  [0, 4, 9].forEach(at);
  expect(write).not.toHaveBeenCalled();
  at(11);
  expect(write).toHaveBeenLastCalledWith("pod:1", { positionSec: 11, played: false });
  at(14);
  mark.flush();
  mark.flush();
  expect(write).toHaveBeenCalledTimes(2);
  at(17);
  mark.tick(track("song"), 1);
  expect(write).toHaveBeenLastCalledWith("pod:1", { positionSec: 17, played: false });
  mark.tick(track("song"), 50);
  mark.finished(track("song"));
  expect(write).toHaveBeenCalledTimes(3);
  mark.finished(track("book:1"));
  expect(write).toHaveBeenLastCalledWith("book:1", { positionSec: 0, played: true });
});

it("goes on where it was left, unless that is the end or it is a song", () => {
  const heard = { positionSec: 300, played: false };
  useHeard.setState({
    "pod:1": heard,
    song: heard,
    "pod:2": { ...heard, positionSec: 595 },
    "pod:3": { ...heard, played: true },
  });
  expect(["pod:1", "song", "pod:2", "pod:3", "pod:4"].map((id) => resumeAt(track(id)))).toEqual([300, 0, 0, 0, 0]);
});

it("knows the next chapter of a book", () => {
  const parts = ["book:1", "book:2", "book:3"].map((id) => ({ track: track(id), publishedAt: null }));
  const done = { positionSec: 0, played: true };
  expect(nextPart(parts, {})).toBe(0);
  expect(nextPart(parts, { "book:1": done })).toBe(1);
  expect(nextPart(parts, { "book:1": done, "book:2": { positionSec: 9, played: false } })).toBe(1);
  expect(nextPart(parts, { "book:1": done, "book:2": done, "book:3": done })).toBe(0);
});
