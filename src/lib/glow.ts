/** Where the blobs of the background glow are. Both ways of drawing them share this and one clock. */

/** Seconds of one lap of the window, as chosen in Settings. */
export const LAP = { min: 30, max: 180, step: 10, normal: 90 };
/** 0 is from before it could be chosen. */
export const lapSeconds = (chosen: number) => Math.min(Math.max(chosen || LAP.normal, LAP.min), LAP.max);
/** From full speed to a stand. */
export const COAST_MS = 1600;

const TURN = Math.PI * 2;

/** `at` is where on the lap it starts; the others are how far and how often it strays from an even pace. */
const BLOBS = [
  { at: 0, sway: 0.05, waves: 1, dips: 2, size: 0.95 },
  { at: 0.13, sway: 0.04, waves: 2, dips: 3, size: 0.7 },
  { at: 0.3, sway: 0.055, waves: 1, dips: 1, size: 1 },
  { at: 0.44, sway: 0.045, waves: 2, dips: 2, size: 0.75 },
  { at: 0.58, sway: 0.05, waves: 1, dips: 3, size: 0.95 },
  { at: 0.74, sway: 0.04, waves: 2, dips: 1, size: 0.72 },
  { at: 0.88, sway: 0.055, waves: 1, dips: 2, size: 0.85 },
];

export interface Blob {
  x: number;
  y: number;
  /** Against the square root of the window's area. */
  size: number;
  /** How far it has swollen, about 1. */
  swell: number;
  /** In the second glow colour. */
  second: boolean;
}

/** From a circle to a rectangle with round corners. */
const squared = (v: number) => Math.sign(v) * Math.abs(v) ** 0.62;

/** The blobs at `u` of a lap. Every wave has a whole number of turns, so 1 is the same as 0. */
export function blobsAt(u: number, width: number, height: number): Blob[] {
  return BLOBS.map(({ at, sway, waves, dips, size }, i) => {
    const angle = TURN * (u + at + sway * Math.sin(TURN * (waves * u + at * 3))) - 1.1;
    const reach = 0.98 - (0.17 * (1 + Math.sin(TURN * (dips * u + at * 5)))) / 2;
    return {
      x: (width / 2) * (1 + reach * squared(Math.cos(angle))),
      y: (height / 2) * (1 + reach * squared(Math.sin(angle))),
      size,
      swell: 1 + 0.2 * Math.sin(TURN * ((dips + 1) * u + at * 7)),
      second: i % 2 === 1,
    };
  });
}

/** The speed after `ms` more, on its way to full (1) or to a stand (0). */
export function coast(rate: number, playing: boolean, ms: number): number {
  const step = ms / COAST_MS;
  return playing ? Math.min(1, rate + step) : Math.max(0, rate - step);
}
