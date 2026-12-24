/** Days as `yyyy-mm-dd`, the way a date input gives them, without a time or a time zone. */

const pad = (n: number, digits = 2) => String(n).padStart(digits, "0");
export const toDay = (date: Date) => `${pad(date.getFullYear(), 4)}-${pad(date.getMonth() + 1)}-${pad(date.getDate())}`;

/** Local midnight of a day, `later` days on. */
export function dateOf(day: string, later = 0): Date {
  const [y, m, d] = day.split("-").map(Number);
  return new Date(y, m - 1, d + later);
}

export const addDays = (day: string, days: number) => toDay(dateOf(day, days));

/** The same day of another month, or that month's last day when it is shorter. */
export function addMonths(day: string, months: number): string {
  const [y, m, d] = day.split("-").map(Number);
  const last = new Date(y, m + months, 0).getDate();
  return toDay(new Date(y, m - 1 + months, Math.min(d, last)));
}

/** 0 is Sunday. Vietnam starts on Monday; plain English is taken as American, as its dates are. */
export const firstWeekday = (language: string) => (language === "vi" ? 1 : 0);

/** The weeks a month's calendar shows, whole ones, so with some days of the months around it. */
export function weeksOf(day: string, language: string): string[][] {
  const first = `${day.slice(0, 8)}01`;
  const start = addDays(first, -((dateOf(first).getDay() - firstWeekday(language) + 7) % 7));
  const weeks: string[][] = [];
  for (let at = start; !weeks.length || at.slice(0, 7) === day.slice(0, 7); at = addDays(at, 7)) weeks.push(Array.from({ length: 7 }, (_, i) => addDays(at, i)));
  return weeks;
}

const monthFirst = (language: string) => language !== "vi";

/** As the language writes it in numbers: 24/12/2026 or 12/24/2026. */
export function writeDay(day: string, language: string): string {
  const [y, m, d] = day.split("-");
  return (monthFirst(language) ? [m, d, y] : [d, m, y]).join("/");
}

/** Reads what `writeDay` writes, looser about zeros and separators, and `yyyy-mm-dd`. Null when there is no such day. */
export function readDay(text: string, language: string): string | null {
  const iso = /^(\d{4})-(\d{1,2})-(\d{1,2})$/.exec(text.trim());
  const local = /^(\d{1,2})[/.\- ](\d{1,2})[/.\- ](\d{4})$/.exec(text.trim());
  if (!iso && !local) return null;
  const [y, m, d] = (iso ? iso.slice(1) : monthFirst(language) ? [local![3], local![1], local![2]] : [local![3], local![2], local![1]]).map(Number);
  const date = new Date(y, m - 1, d);
  return y >= 1000 && date.getMonth() === m - 1 && date.getDate() === d ? toDay(date) : null;
}
