import { expect, it } from "vitest";
import type { Stats } from "./data";
import { columnsOf, daysIn, rangeStart } from "./statsRange";

const stats = (days: [string, number][]) => ({ days: days.map(([date, listenedSec]) => ({ date, plays: 1, listenedSec })) }) as unknown as Stats;

it("starts at a local midnight, across a month and a year", () => {
  const now = new Date(2027, 0, 3, 0, 0, 1);
  expect(rangeStart("week", now)).toBe(new Date(2026, 11, 28).getTime());
  expect(rangeStart("month", now)).toBe(new Date(2026, 11, 5).getTime());
  expect(rangeStart("year", now)).toBe(new Date(2027, 0, 1).getTime());
  expect(rangeStart("all", now)).toBeNull();
});

it("puts each day's listening in its own column", () => {
  const now = new Date(2027, 0, 3, 23, 59);
  const listened = stats([["2026-12-27", 9], ["2026-12-28", 1], ["2027-01-01", 2], ["2027-01-03", 3]]);
  expect(columnsOf("week", listened, "en", now).map((c) => c.seconds)).toEqual([1, 0, 0, 0, 2, 0, 3]);
  expect(columnsOf("month", listened, "en", now)).toHaveLength(30);
  expect(columnsOf("year", listened, "en", now).map((c) => c.seconds)).toEqual([5]);
  expect(columnsOf("all", listened, "en", now)).toMatchObject([{ short: "2026", seconds: 10 }, { short: "2027", seconds: 5 }]);
});

it("counts the days so far, the first and today included", () => {
  const now = new Date(2027, 0, 3, 12);
  expect(daysIn("week", stats([]), now)).toBe(7);
  expect(daysIn("year", stats([]), now)).toBe(3);
  expect(daysIn("all", stats([["2026-12-31", 1]]), now)).toBe(4);
  expect(daysIn("all", stats([]), now)).toBe(1);
});
