import { describe, expect, it } from "vitest";
import { parseLink } from "./links";

describe("parseLink", () => {
  it.each([
    ["https://music.youtube.com/watch?v=ab-1&list=x", "track", "ab-1"],
    ["https://youtu.be/ab_2?t=3", "track", "ab_2"],
    ["https://www.youtube.com/playlist?list=PL1", "playlist", "PL1"],
    ["https://music.youtube.com/browse/MPRE9", "album", "MPRE9"],
    ["https://music.youtube.com/channel/UC1", "artist", "UC1"],
  ])("reads %s", (url, kind, id) => expect(parseLink(url)).toEqual({ kind, id }));

  it.each(["hello", "https://evil.com/watch?v=a", "https://youtube.com.evil.com/watch?v=a", "https://youtube.com/feed", "https://youtu.be/a%2Fb"])(
    "ignores %s",
    (url) => expect(parseLink(url)).toBeNull(),
  );
});
