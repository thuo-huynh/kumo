import { expect, it } from "vitest";
import { collect, daysUntil } from "./Upcoming";

it("counts whole days to a release", () => {
  const now = new Date(2026, 11, 22, 23, 59);
  expect(daysUntil("2026-12-22", now)).toBe(0);
  expect(daysUntil("2027-01-01", now)).toBe(10);
});

it("keeps the other artists' releases when one request fails", async () => {
  const release = (artist: string, date: string) => ({ artist, title: "x", date });
  const { releases, failed } = await collect(
    ["a", "b", "c"],
    async (name) => {
      if (name === "b") throw new Error("503");
      return [release(name, name === "a" ? "2027-02-01" : "2027-01-01")];
    },
    async () => {},
  );
  expect(releases.map((r) => r.artist)).toEqual(["c", "a"]);
  expect(failed).toBeTruthy();
});
