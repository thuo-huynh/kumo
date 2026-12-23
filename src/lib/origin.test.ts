import { expect, test } from "vitest";
import { isYoutube, originOf } from "./origin";

test("a prefix says where a Track comes from", () => {
  expect(["dQw4w9WgXcQ", "local:3f", "pod:1:e", "book:47:1", "radio:0c"].map(originOf)).toEqual([
    "youtube",
    "local",
    "podcast",
    "audiobook",
    "radio",
  ]);
  expect(isYoutube("local:x")).toBe(false);
});
