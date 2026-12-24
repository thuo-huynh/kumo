import { coverUrl, type Track } from "./api";
import { blend } from "./color";

export const BACKGROUNDS = ["cover", "theme", "clear", "light"] as const;
export type Background = (typeof BACKGROUNDS)[number];
/** Width and height. */
export const SHAPES = { tall: [1080, 1350], square: [1080, 1080], wide: [1600, 900] } as const;
export type Shape = keyof typeof SHAPES;

export interface CardLook {
  background: Background;
  shape: Shape;
  /** Of the Theme that is worn. */
  colors: { background: string; text: string; accent: string; glow: string };
  /** The cover's colour, thinned until the Theme's text reads on it. */
  wash?: string;
}

const PAD = 88;
const COVER = 150;
const LARGEST = 92;
const SMALLEST = 34;

function wrap(context: CanvasRenderingContext2D, text: string, width: number): string[] {
  const rows: string[] = [];
  let row = "";
  for (const word of text.split(" ")) {
    const next = row ? `${row} ${word}` : word;
    if (row && context.measureText(next).width > width) {
      rows.push(row);
      row = word;
    } else row = next;
  }
  return [...rows, row];
}

export const image = (url: string) =>
  new Promise<HTMLImageElement | null>((done) => {
    const element = new Image();
    element.crossOrigin = "anonymous";
    element.onload = () => done(element);
    element.onerror = () => done(null);
    element.src = url;
  });

/** The middle of a cover, which may be a wide picture of a video, in a square. */
export function drawCover(context: CanvasRenderingContext2D, cover: HTMLImageElement, x: number, y: number, size: number) {
  const { naturalWidth: width, naturalHeight: height } = cover;
  const side = Math.min(width, height);
  context.drawImage(cover, (width - side) / 2, (height - side) / 2, side, side, x, y, size, size);
}

export const cardCover = (track: Track) => (track.thumbnailUrl ? image(coverUrl(track.thumbnailUrl, 226)) : Promise.resolve(null));

/** The mark of assets/brand, `height` tall. */
function mark(context: CanvasRenderingContext2D, x: number, y: number, height: number, color: string) {
  const s = height / 250;
  context.fillStyle = color;
  context.beginPath();
  for (const [barX, barY] of [
    [0, 206],
    [33, 176],
    [66, 142],
    [99, 104],
    [132, 60],
  ]) {
    context.rect(x + barX * s, y + barY * s, 20 * s, (250 - barY) * s);
  }
  context.rect(x + 165 * s, y + 152 * s, 98 * s, 98 * s);
  context.fill();
  for (const [centerX, centerY, radius] of [
    [263, 152, 98],
    [338, 194, 56],
  ]) {
    context.beginPath();
    context.arc(x + centerX * s, y + centerY * s, radius * s, 0, Math.PI * 2);
    context.fill();
  }
}

/** Draws a few lyric lines with the Track they are from. */
export function drawCard(
  canvas: HTMLCanvasElement,
  track: Track,
  lines: string[],
  cover: HTMLImageElement | null,
  { background, shape, colors, wash }: CardLook,
) {
  const [width, height] = SHAPES[shape];
  canvas.width = width;
  canvas.height = height;
  const context = canvas.getContext("2d");
  if (!context) return;
  const style = getComputedStyle(document.documentElement);
  const font = style.getPropertyValue("--k-font-ui") || "sans-serif";
  const light = background === "light";
  const text = light ? "#17140f" : colors.text;
  const accent = light ? "#17140f" : colors.accent;

  if (background !== "clear") {
    context.fillStyle = light ? "#f7f4ee" : colors.background;
    context.fillRect(0, 0, width, height);
  }
  if (background === "cover" || background === "theme") {
    const tint = background === "cover" && wash ? wash : blend(colors.glow, 0.3, colors.background);
    for (const [x, y, reach] of [
      [0, 0, 1],
      [width, height, 0.75],
    ]) {
      const gradient = context.createRadialGradient(x, y, 0, x, y, Math.hypot(width, height) * 0.8 * reach);
      gradient.addColorStop(0, tint);
      gradient.addColorStop(1, `${tint}00`);
      context.fillStyle = gradient;
      context.fillRect(0, 0, width, height);
    }
  }

  if (cover) drawCover(context, cover, PAD, PAD, COVER);
  const left = cover ? PAD + COVER + 32 : PAD;
  context.fillStyle = text;
  context.textBaseline = "middle";
  context.font = `700 42px ${font}`;
  context.fillText(track.title, left, PAD + 48, width - left - PAD);
  context.font = `500 34px ${font}`;
  context.globalAlpha = 0.8;
  context.fillText(track.artists.join(", "), left, PAD + 104, width - left - PAD);
  context.globalAlpha = 1;

  // As large as the lines still fit, in what is left between the cover and the mark.
  const top = PAD + COVER + 40;
  const bottom = height - PAD - 90;
  let size = LARGEST;
  let blocks: string[][] = [];
  let needed = 0;
  for (; size >= SMALLEST; size -= 4) {
    context.font = `800 ${size}px ${font}`;
    blocks = lines.map((line) => wrap(context, line, width - PAD * 2));
    needed = blocks.reduce((sum, rows) => sum + rows.length * size * 1.16, 0) + (blocks.length - 1) * size * 0.6;
    if (needed <= bottom - top) break;
  }
  let y = top + Math.max((bottom - top - needed) / 2, 0) + size * 0.58;
  for (const rows of blocks) {
    for (const row of rows) {
      if (y < bottom + size) context.fillText(row, PAD, y, width - PAD * 2);
      y += size * 1.16;
    }
    y += size * 0.6;
  }

  mark(context, PAD, height - PAD - 44, 44, accent);
  context.fillStyle = text;
  context.font = `800 38px ${font}`;
  context.fillText("Kumo", PAD + 88, height - PAD - 20);
}

export async function png(canvas: HTMLCanvasElement): Promise<Uint8Array> {
  return new Uint8Array(await (await pngBlob(canvas)).arrayBuffer());
}

export async function pngBlob(canvas: HTMLCanvasElement): Promise<Blob> {
  const blob = await new Promise<Blob | null>((done) => canvas.toBlob(done, "image/png"));
  if (!blob) throw new Error("Could not draw the card");
  return blob;
}
