/** A cover's colours, spread out behind text that has to stay readable on them. */
import { blend, contrast, READABLE } from "./color";
import { primaryText, secondaryText, type Glow, type Theme } from "./theme";

const CELLS = 4;
/** Pixels of the cover looked at for each, on a side. */
const PATCH = 8;
const hex = (rgb: number[]) => `#${rgb.map((c) => c.toString(16).padStart(2, "0")).join("")}`;

/** The colour, darker or paler until both texts of the Theme read on it, with a little of the background in it. */
export function calm(color: string, theme: Pick<Theme, "base" | "keys">, glow: Glow): string {
  const texts = [primaryText(theme, glow), secondaryText(theme, glow)];
  const away = theme.base === "dark" ? "#000000" : "#ffffff";
  for (let share = 0.88; share > 0; share -= 0.04) {
    const next = blend(blend(color, share, away), 0.88, theme.keys.background);
    if (texts.every((text) => contrast(text, next) >= READABLE + 0.1)) return next;
  }
  return theme.keys.background;
}

/** The mean colour of one patch, in which the strong colours count most: a plain mean of a busy cover is grey. */
export function vivid(pixels: ArrayLike<number>, column: number, row: number): number[] {
  const sum = [0, 0, 0];
  let all = 0;
  for (let y = row * PATCH; y < (row + 1) * PATCH; y++)
    for (let x = column * PATCH; x < (column + 1) * PATCH; x++) {
      const at = (y * CELLS * PATCH + x) * 4;
      const rgb = [pixels[at], pixels[at + 1], pixels[at + 2]];
      const weight = 0.02 + ((Math.max(...rgb) - Math.min(...rgb)) / 255) ** 2;
      rgb.forEach((c, i) => (sum[i] += c * weight));
      all += weight;
    }
  return sum.map((c) => Math.round(c / all));
}

const smooth = (x: number) => x * x * (3 - 2 * x);

/** Four by four colours of the cover, run into each other. */
export function field(target: CanvasRenderingContext2D, image: CanvasImageSource, theme: Pick<Theme, "base" | "keys">, glow: Glow) {
  const { width, height } = target.canvas;
  target.imageSmoothingQuality = "high";
  target.drawImage(image, 0, 0, CELLS * PATCH, CELLS * PATCH);
  const seen = target.getImageData(0, 0, CELLS * PATCH, CELLS * PATCH).data;
  const cells = Array.from({ length: CELLS * CELLS }, (_, i) => {
    const color = calm(hex(vivid(seen, i % CELLS, Math.floor(i / CELLS))), theme, glow);
    return [1, 3, 5].map((at) => parseInt(color.slice(at, at + 2), 16));
  });
  const out = target.createImageData(width, height);
  for (let y = 0; y < height; y++) {
    const v = (y / (height - 1)) * (CELLS - 1);
    const row = Math.min(Math.floor(v), CELLS - 2);
    const down = smooth(v - row);
    for (let x = 0; x < width; x++) {
      const u = (x / (width - 1)) * (CELLS - 1);
      const column = Math.min(Math.floor(u), CELLS - 2);
      const along = smooth(u - column);
      const cell = (r: number, c: number) => cells[r * CELLS + c];
      const at = (y * width + x) * 4;
      // A little noise, or the dark steps show as bands.
      const grain = Math.random() - 0.5;
      for (let i = 0; i < 3; i++) {
        const top = cell(row, column)[i] * (1 - along) + cell(row, column + 1)[i] * along;
        const bottom = cell(row + 1, column)[i] * (1 - along) + cell(row + 1, column + 1)[i] * along;
        out.data[at + i] = Math.round(top * (1 - down) + bottom * down + grain);
      }
      out.data[at + 3] = 255;
    }
  }
  target.putImageData(out, 0, 0);
}
