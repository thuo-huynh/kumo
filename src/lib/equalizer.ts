/** The equalizer's bands and built-in presets. */
export const BANDS = [31, 62, 125, 250, 500, 1000, 2000, 4000, 8000, 16000];
export const RANGE = 12;

export const PRESETS: Record<"flat" | "bass" | "treble" | "vocal" | "rock" | "electronic" | "acoustic", number[]> = {
  flat: [0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
  bass: [6, 5, 4, 2, 0, 0, 0, 0, 0, 0],
  treble: [0, 0, 0, 0, 0, 1, 2, 4, 5, 6],
  vocal: [-2, -2, -1, 1, 3, 4, 3, 2, 0, -1],
  rock: [4, 3, 2, 0, -1, -1, 1, 2, 3, 4],
  electronic: [5, 4, 1, 0, -2, 0, 0, 2, 4, 5],
  acoustic: [3, 3, 2, 1, 1, 1, 2, 2, 2, 1],
};

/** Ten gains, whatever was stored. */
export const gains = (stored: number[]) => BANDS.map((_, i) => Math.max(-RANGE, Math.min(RANGE, stored[i] ?? 0)));
