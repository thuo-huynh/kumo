/** Colour arithmetic on `#rrggbb`: mixing, and contrast as WCAG 2 measures it. */

type Rgb = [number, number, number];

export const HEX = /^#[0-9a-f]{6}$/i;

/** Its red, green and blue, 0 to 255. */
export const parse = (hex: string) => [1, 3, 5].map((i) => parseInt(hex.slice(i, i + 2), 16)) as Rgb;
const format = (rgb: Rgb) => `#${rgb.map((c) => Math.round(c).toString(16).padStart(2, "0")).join("")}`;

/** `share` (0 to 1) of `top` over `bottom`, as `color-mix(in srgb)` gives. */
export function blend(top: string, share: number, bottom: string): string {
  const a = parse(top);
  const b = parse(bottom);
  return format(a.map((c, i) => c * share + b[i] * (1 - share)) as Rgb);
}

function luminance(hex: string): number {
  const [r, g, b] = parse(hex).map((c) => {
    const v = c / 255;
    return v <= 0.04045 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4;
  });
  return 0.2126 * r + 0.7152 * g + 0.0722 * b;
}

/** From 1 (the same) to 21 (black on white). */
export function contrast(a: string, b: string): number {
  const [low, high] = [luminance(a), luminance(b)].sort((x, y) => x - y);
  return (high + 0.05) / (low + 0.05);
}

export const READABLE = 4.5;

/**
 * `color` moved towards `towards` only as far as it takes to read on every one of `backgrounds`.
 * When even `towards` does not read, that is what comes back.
 */
export function readable(color: string, backgrounds: string[], towards: string, needed = READABLE): string {
  for (let share = 0; share <= 1; share += 0.05) {
    const next = share ? blend(towards, share, color) : color;
    if (backgrounds.every((b) => contrast(next, b) >= needed)) return next;
  }
  return towards;
}

/** Lines and shapes need less contrast than text (WCAG 1.4.11). */
export const VISIBLE = 3;

/** The colour, as bright as it gets while a line of it still stands out from every one of these light `backgrounds`. */
export function vibrant(color: string, backgrounds: string[]): string {
  const rgb = parse(color);
  let best = color;
  for (let by = 1.04; Math.max(...rgb) * by <= 255; by += 0.04) {
    const next = format(rgb.map((c) => c * by) as Rgb);
    if (!backgrounds.every((b) => contrast(next, b) >= VISIBLE)) break;
    best = next;
  }
  return best;
}

/** True for black, white and the greys between: no colour to give an app. */
export function colourless(color: string): boolean {
  const rgb = parse(color);
  return Math.max(...rgb) - Math.min(...rgb) < 24;
}

/** The same hue and lightness with at least this saturation (0 to 1), so a pale cover still gives a colour that shows. */
export function lively(color: string, saturation = 0.85): string {
  const rgb = parse(color).map((c) => c / 255);
  const middle = (Math.max(...rgb) + Math.min(...rgb)) / 2;
  const reach = 1 - Math.abs(2 * middle - 1);
  const now = reach && (Math.max(...rgb) - Math.min(...rgb)) / reach;
  if (!now || now >= saturation) return color;
  return format(rgb.map((c) => (middle + ((c - middle) * saturation) / now) * 255) as Rgb);
}

/** Near-black or white, whichever reads better on this colour. */
export const onColor = (hex: string) => (contrast("#0f0d0b", hex) >= contrast("#ffffff", hex) ? "#0f0d0b" : "#ffffff");
