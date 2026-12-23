/** What the Stats page can look back over, and its columns. */
import type { Stats } from "./data";

export const RANGES = ["week", "month", "year", "all"] as const;
export type Range = (typeof RANGES)[number];

const DAYS = { week: 7, month: 30 };

/** Local midnight that starts the range, today included; null for everything. */
export function rangeStart(range: Range, now = new Date()): number | null {
  if (range === "all") return null;
  if (range === "year") return new Date(now.getFullYear(), 0, 1).getTime();
  return new Date(now.getFullYear(), now.getMonth(), now.getDate() - (DAYS[range] - 1)).getTime();
}

/** By the calendar, so a day with 23 or 25 hours is one day. */
function daysSince(from: Date, now: Date) {
  const day = (d: Date) => Date.UTC(d.getFullYear(), d.getMonth(), d.getDate());
  return Math.round((day(now) - day(from)) / 86_400_000) + 1;
}

const two = (n: number) => String(n).padStart(2, "0");
const local = (date: string) => new Date(`${date}T00:00`);

/** How many days the range has had so far. */
export function daysIn(range: Range, stats: Stats, now = new Date()): number {
  const from = range === "all" ? stats.days[0] && local(stats.days[0].date) : new Date(rangeStart(range, now)!);
  return from ? Math.max(daysSince(from, now), 1) : 1;
}

/** Days for 7 and 30 days, months for this year, years for everything. */
export function columnsOf(range: Range, stats: Stats, language: string, now = new Date()) {
  const seconds = (prefix: string) => stats.days.reduce((sum, d) => (d.date.startsWith(prefix) ? sum + d.listenedSec : sum), 0);
  if (range === "all") {
    const first = Number(stats.days[0]?.date.slice(0, 4) ?? now.getFullYear());
    return Array.from({ length: now.getFullYear() - first + 1 }, (_, i) => {
      const year = String(first + i);
      return { short: year, name: year, seconds: seconds(year) };
    });
  }
  if (range === "year") {
    const short = new Intl.DateTimeFormat(language, { month: "short" });
    const long = new Intl.DateTimeFormat(language, { month: "long", year: "numeric" });
    return Array.from({ length: now.getMonth() + 1 }, (_, month) => {
      const at = new Date(now.getFullYear(), month, 1);
      return {
        short: language === "vi" ? `T${month + 1}` : short.format(at),
        name: long.format(at),
        seconds: seconds(`${now.getFullYear()}-${two(month + 1)}`),
      };
    });
  }
  const from = new Date(rangeStart(range, now)!);
  const weekday = new Intl.DateTimeFormat(language, { weekday: "short" });
  const long = new Intl.DateTimeFormat(language, { dateStyle: "full" });
  return Array.from({ length: DAYS[range] }, (_, i) => {
    const at = new Date(from.getFullYear(), from.getMonth(), from.getDate() + i);
    const last = i === DAYS[range] - 1;
    return {
      short: range === "week" ? weekday.format(at) : last || (i % 7 === 1 && i < 28) ? `${at.getDate()}/${at.getMonth() + 1}` : "",
      name: long.format(at),
      seconds: seconds(`${at.getFullYear()}-${two(at.getMonth() + 1)}-${two(at.getDate())}`),
    };
  });
}
