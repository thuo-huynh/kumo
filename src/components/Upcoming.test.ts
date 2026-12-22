import { expect, it } from "vitest";
import { daysUntil } from "./Upcoming";

it("counts whole days to a release", () => {
  const now = new Date(2026, 11, 22, 23, 59);
  expect(daysUntil("2026-12-22", now)).toBe(0);
  expect(daysUntil("2027-01-01", now)).toBe(10);
});
