import type { LyricLine } from "./api";

/** The line being sung, or -1 before the first one. */
export function activeLine(lines: LyricLine[], positionMs: number, offsetMs: number): number {
  let low = 0;
  let high = lines.length;
  while (low < high) {
    const middle = (low + high) >> 1;
    if (lines[middle].timeMs + offsetMs <= positionMs) low = middle + 1;
    else high = middle;
  }
  return low - 1;
}

/** `mm:ss.xx`, as `.lrc` files write times. */
export function lrcTime(ms: number): string {
  const cs = Math.max(0, Math.round(ms / 10));
  const two = (n: number) => String(n).padStart(2, "0");
  return `${two(Math.floor(cs / 6000))}:${two(Math.floor(cs / 100) % 60)}.${two(cs % 100)}`;
}

/** The time written, in milliseconds, or null when it is not one. */
export function parseTime(text: string): number | null {
  const found = /^(\d{1,3}):([0-5]?\d(?:\.\d{1,3})?)$/.exec(text.trim());
  return found ? Number(found[1]) * 60_000 + Math.round(Number(found[2]) * 1000) : null;
}
