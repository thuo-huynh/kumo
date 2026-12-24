/** What the Visualizer draws from the engine's spectrum. The aurora is in `aurora.ts`. */
export const STYLES = ["spectrum", "ring", "wave", "aurora"] as const;
export type VisualizerStyle = (typeof STYLES)[number];

export const BANDS = 48;

/** The spectrum as it is shown: it follows what is heard, quick to rise and slow to fall. All from 0 to 1. */
export interface Levels {
  bands: number[];
  /** Where each band was highest a moment ago, falling. */
  peaks: number[];
  bass: number;
  middle: number;
  treble: number;
}

export const silence = (): Levels => ({ bands: Array(BANDS).fill(0), peaks: Array(BANDS).fill(0), bass: 0, middle: 0, treble: 0 });

const RISE = 0.05;
const FALL = 0.28;
const PEAK_FALL = 0.35;

/**
 * Moves the levels towards the last report by `dt` seconds. The engine reports 30 times a second and
 * a screen draws more often, so what is between two reports is made here.
 */
export function follow(levels: Levels, heard: number[], dt: number) {
  const ease = (from: number, to: number, slower = 1) => from + (to - from) * (1 - Math.exp(-dt / ((to > from ? RISE : FALL) * slower)));
  for (let i = 0; i < BANDS; i++) {
    levels.bands[i] = ease(levels.bands[i], heard[i] ?? 0);
    levels.peaks[i] = Math.max(levels.bands[i], levels.peaks[i] - PEAK_FALL * dt);
  }
  const mean = (from: number, to: number) => {
    let sum = 0;
    for (let i = from; i < to; i++) sum += heard[i] ?? 0;
    return sum / (to - from);
  };
  // Slower than the bands: these light the whole picture, which must not flicker.
  levels.bass = ease(levels.bass, mean(0, 12), 2.5);
  levels.middle = ease(levels.middle, mean(12, 32), 2.5);
  levels.treble = ease(levels.treble, mean(32, BANDS), 2.5);
}

/** Nothing left to see fall. */
export const settled = ({ bands, peaks, bass }: Levels) => bass < 0.004 && bands.every((b) => b < 0.004) && peaks.every((p) => p < 0.004);

export interface Look {
  width: number;
  height: number;
  /** The Accent, and the Theme's second colour. */
  color: string;
  second: string;
  time: number;
}

const clear = (color: string, percent: number) => `color-mix(in srgb, ${color} ${percent}%, transparent)`;

/** The level at any point from 0 to 1 along the spectrum. */
function between(bands: number[], x: number) {
  const at = Math.min(Math.max(x, 0), 1) * (BANDS - 1);
  const i = Math.min(BANDS - 2, Math.floor(at));
  return bands[i] + (bands[i + 1] - bands[i]) * (at - i);
}

function spectrum(ctx: CanvasRenderingContext2D, { bands, peaks }: Levels, { width, height, color, second }: Look) {
  const step = width / BANDS;
  const bar = step * 0.62;
  const floor = height * 0.76;
  const tallest = height * 0.7;
  const up = ctx.createLinearGradient(0, floor, 0, floor - tallest);
  up.addColorStop(0, `color-mix(in srgb, ${second} 75%, ${color})`);
  up.addColorStop(0.55, color);
  up.addColorStop(1, `color-mix(in srgb, ${color} 55%, white)`);
  const down = ctx.createLinearGradient(0, floor, 0, height);
  down.addColorStop(0, clear(color, 30));
  down.addColorStop(1, "transparent");
  const bars = (fill: string | CanvasGradient, y: (h: number) => number, scale: number) => {
    ctx.fillStyle = fill;
    ctx.beginPath();
    bands.forEach((level, i) => {
      const h = Math.max(bar * 0.3, level * tallest) * scale;
      ctx.roundRect(i * step + (step - bar) / 2, y(h), bar, h, Math.min(bar * 0.3, h / 2));
    });
    ctx.fill();
  };
  bars(up, (h) => floor - h, 1);
  // As if they stood on a dark floor.
  bars(down, () => floor + height * 0.012, 0.32);
  ctx.fillStyle = `color-mix(in srgb, ${color} 40%, white)`;
  peaks.forEach((peak, i) => {
    if (peak > 0.02) ctx.fillRect(i * step + (step - bar) / 2, floor - peak * tallest - height * 0.014, bar, Math.max(2, height * 0.004));
  });
}

function ring(ctx: CanvasRenderingContext2D, { bands, bass }: Levels, { width, height, color, second, time }: Look) {
  const size = Math.min(width, height);
  const radius = size * (0.235 + 0.02 * bass);
  ctx.save();
  ctx.translate(width / 2, height / 2);
  const halo = ctx.createRadialGradient(0, 0, radius * 0.5, 0, 0, size * 0.5);
  halo.addColorStop(0, "transparent");
  halo.addColorStop(0.32, clear(color, 10 + bass * 26));
  halo.addColorStop(1, "transparent");
  ctx.fillStyle = halo;
  ctx.fillRect(-size / 2, -size / 2, size, size);
  ctx.rotate(time * 0.05);
  const rays = BANDS * 2;
  const out = ctx.createRadialGradient(0, 0, radius, 0, 0, radius * 2);
  out.addColorStop(0, `color-mix(in srgb, ${second} 60%, ${color})`);
  out.addColorStop(0.45, color);
  out.addColorStop(1, `color-mix(in srgb, ${color} 45%, white)`);
  ctx.lineCap = "round";
  // Mirrored, so the low end meets itself at the top. Long rays outwards, short ones in.
  for (const [style, reach, thick] of [
    [out, 0.85, 0.5],
    [clear(color, 35), -0.22, 0.3],
  ] as const) {
    ctx.strokeStyle = style;
    ctx.lineWidth = ((radius * Math.PI * 2) / rays) * thick;
    ctx.beginPath();
    for (let i = 0; i < rays; i++) {
      const level = bands[i < BANDS ? i : rays - 1 - i];
      const angle = ((i + 0.5) / rays) * Math.PI * 2 - Math.PI / 2;
      const from = radius * (reach > 0 ? 1.03 : 0.96);
      const to = from + radius * reach * (0.02 + level);
      ctx.moveTo(Math.cos(angle) * from, Math.sin(angle) * from);
      ctx.lineTo(Math.cos(angle) * to, Math.sin(angle) * to);
    }
    ctx.stroke();
  }
  ctx.restore();
}

/** Strands of a ribbon, one behind another. */
const STRANDS = 14;

function wave(ctx: CanvasRenderingContext2D, { bands, bass }: Levels, { width, height, color, second, time }: Look) {
  // Neighbours evened out twice, or the ribbon would have corners.
  let even = bands;
  for (let k = 0; k < 2; k++) even = even.map((_, i) => [-2, -1, 0, 1, 2].reduce((sum, d) => sum + even[Math.min(BANDS - 1, Math.abs(i + d))], 0) / 5);
  ctx.globalCompositeOperation = "lighter";
  ctx.lineJoin = "round";
  for (let s = 0; s < STRANDS; s++) {
    const back = s / (STRANDS - 1);
    ctx.strokeStyle = `color-mix(in srgb, ${second} ${Math.round(back * 85)}%, ${color})`;
    ctx.globalAlpha = 0.85 * (1 - back) ** 1.4 + 0.1;
    ctx.lineWidth = height * (s ? 0.0022 : 0.005);
    ctx.beginPath();
    for (let x = 0; x <= width + 4; x += 4) {
      const u = x / width;
      const ends = Math.sin(Math.PI * Math.min(1, u)) ** 1.5;
      const loud = between(even, Math.abs(u - 0.5) * 1.7);
      const swing =
        Math.sin(u * 9 - time * 1.5 + back * 1.9) * 0.6 + Math.sin(u * 21 + time * 2.3 - back * 3.1) * 0.28 + Math.sin(u * 4.2 - time * 0.7 + back) * 0.35;
      const y = height / 2 + swing * ends * height * (0.03 + 0.42 * loud + 0.08 * bass) * (1 - back * 0.45);
      if (x) ctx.lineTo(x, y);
      else ctx.moveTo(x, y);
    }
    ctx.stroke();
  }
  ctx.globalCompositeOperation = "source-over";
}

/** The aurora where WebGL is missing: three soft curtains, one each for bass, middle and treble. */
function curtains(ctx: CanvasRenderingContext2D, levels: Levels, { width, height, color, second, time }: Look) {
  [levels.bass, levels.middle, levels.treble].forEach((level, c) => {
    const fade = ctx.createLinearGradient(0, height * 0.1, 0, height);
    fade.addColorStop(0, "transparent");
    fade.addColorStop(0.7, clear(c === 1 ? second : color, 20 + level * 45));
    fade.addColorStop(1, "transparent");
    ctx.fillStyle = fade;
    ctx.beginPath();
    ctx.moveTo(0, height);
    for (let x = 0; x <= width + 8; x += 8) {
      const sway = Math.sin((x / width) * 10 + time * (0.6 + c * 0.3) + c * 2);
      ctx.lineTo(x, height * (0.6 - level * 0.4 - c * 0.06) + sway * height * 0.08 * (0.4 + level));
    }
    ctx.lineTo(width, height);
    ctx.fill();
  });
}

const DRAW = { spectrum, ring, wave, aurora: curtains };

export function draw(ctx: CanvasRenderingContext2D, style: VisualizerStyle, levels: Levels, look: Look) {
  ctx.globalAlpha = 1;
  ctx.clearRect(0, 0, look.width, look.height);
  DRAW[style](ctx, levels, look);
  ctx.globalAlpha = 1;
}
