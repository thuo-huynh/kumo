import { describe, expect, it } from "vitest";
import type { Track } from "./api";
import { asBefore, keyName, smartOrder, type Tone } from "./reorder";

const track = (videoId: string): Track => ({ videoId, title: videoId, artists: [], durationSec: 1 });
const tone = (videoId: string, bpm: number | null, key: number | null): Tone => ({ videoId, bpm, key });
const ids = (tracks: Track[]) => tracks.map((t) => t.videoId);

describe("Smart reorder", () => {
  it("names keys by their place on the Camelot wheel", () => {
    expect([keyName(0), keyName(21), keyName(7)]).toEqual(["8B · C", "8A · Am", "9B · G"]);
  });

  it("goes to the closest key and tempo, and keeps what it knows nothing about", () => {
    const tracks = ["start", "blank", "far", "half", "near"].map(track);
    const order = smartOrder(tracks, [
      tone("start", 120, 0),
      tone("far", 160, 6),
      // Half time of 122, a fifth away.
      tone("half", 61, 7),
      tone("near", 121, 21),
      tone("blank", null, null),
    ]);
    expect(ids(order)).toEqual(["start", "near", "half", "far", "blank"]);
    expect(ids(asBefore([...order, track("new")], tracks))).toEqual(["start", "blank", "far", "half", "near", "new"]);
  });
});
