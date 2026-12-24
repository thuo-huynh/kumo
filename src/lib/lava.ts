import type { Painter } from "./drift";
import { blobsAt, type Blob } from "./glow";

type Rgb = readonly [number, number, number];

export interface LavaLook {
  colors: readonly [Rgb, Rgb];
  /** The most any point is covered, 0 to 1. */
  share: number;
}

/** Across the canvas; the browser stretches it to the window, which also softens it. */
const WIDTH = 240;
/** Radius of a drop, against the square root of the canvas's area. */
const RADIUS = 0.165;
/** The sum of what the drops add at which there is lava. */
const EDGE = 0.62;

/** Fills `out` (RGBA) with the drops: near each other they add up past the edge, so they join. */
export function pour(out: Uint8ClampedArray, width: number, height: number, blobs: Blob[], { colors, share }: LavaLook) {
  const [one, two] = colors;
  const unit = Math.sqrt(width * height);
  const reach = blobs.map((b) => (unit * RADIUS * b.size * b.swell) ** 2);
  let at = 0;
  for (let y = 0; y < height; y++)
    for (let x = 0; x < width; x++) {
      let all = 0;
      let second = 0;
      for (let i = 0; i < blobs.length; i++) {
        const blob = blobs[i];
        const pull = reach[i] / ((x - blob.x) ** 2 + (y - blob.y) ** 2 + reach[i] * 0.35);
        all += pull;
        if (blob.second) second += pull;
      }
      const over = Math.min(1, Math.max(0, (all - EDGE) / EDGE));
      const body = over * over * (3 - 2 * over) * 0.95;
      const halo = Math.min(1, all / 0.9) ** 2 * 0.28;
      const mixed = second / all;
      out[at] = one[0] + (two[0] - one[0]) * mixed;
      out[at + 1] = one[1] + (two[1] - one[1]) * mixed;
      out[at + 2] = one[2] + (two[2] - one[2]) * mixed;
      out[at + 3] = 255 * share * Math.max(body, halo);
      at += 4;
    }
}

/** Drops with an edge that melt together and part again, on a small canvas drawn anew every frame (ADR-0029). */
export function lava(box: HTMLElement, look: () => LavaLook): Painter {
  const canvas = document.createElement("canvas");
  canvas.className = "size-full";
  box.append(canvas);
  const context = canvas.getContext("2d");
  let image: ImageData | null = null;
  return {
    show(u) {
      if (!context || !box.clientWidth) return;
      const height = Math.max(40, Math.round((WIDTH * box.clientHeight) / box.clientWidth));
      if (!image || canvas.height !== height || canvas.width !== WIDTH) {
        canvas.width = WIDTH;
        canvas.height = height;
        image = context.createImageData(WIDTH, height);
      }
      pour(image.data, WIDTH, height, blobsAt(u, WIDTH, height), look());
      context.putImageData(image, 0, 0);
    },
    remove: () => canvas.remove(),
  };
}
