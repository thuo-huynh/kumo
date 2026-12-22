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
