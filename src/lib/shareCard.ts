import { coverUrl, type Track } from "./api";

const SIZE = 1080;
const PAD = 80;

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

/** A square PNG of a few lyric lines with the cover, in the current Accent. */
export async function shareCard(track: Track, lines: string[]): Promise<Uint8Array> {
  const canvas = document.createElement("canvas");
  canvas.width = canvas.height = SIZE;
  const context = canvas.getContext("2d");
  if (!context) throw new Error("No canvas");

  const style = getComputedStyle(document.documentElement);
  const font = style.getPropertyValue("--k-font-ui") || "sans-serif";
  context.fillStyle = style.getPropertyValue("--k-bg-base");
  context.fillRect(0, 0, SIZE, SIZE);
  context.globalAlpha = 0.3;
  context.fillStyle = style.getPropertyValue("--k-accent-base");
  context.fillRect(0, 0, SIZE, SIZE);
  context.globalAlpha = 1;

  const cover = track.thumbnailUrl ? await image(coverUrl(track.thumbnailUrl, 226)) : null;
  if (cover) context.drawImage(cover, PAD, PAD, 200, 200);
  const textLeft = cover ? PAD + 232 : PAD;
  context.fillStyle = style.getPropertyValue("--k-fg-primary");
  context.textBaseline = "middle";
  context.font = `700 40px ${font}`;
  context.fillText(track.title, textLeft, PAD + 76, SIZE - textLeft - PAD);
  context.font = `400 32px ${font}`;
  context.globalAlpha = 0.75;
  context.fillText(track.artists.join(", "), textLeft, PAD + 132, SIZE - textLeft - PAD);
  context.globalAlpha = 1;

  context.font = `800 52px ${font}`;
  let y = PAD + 300;
  for (const line of lines) {
    for (const row of wrap(context, line, SIZE - PAD * 2)) {
      if (y > SIZE - PAD) break;
      context.fillText(row, PAD, y, SIZE - PAD * 2);
      y += 68;
    }
    y += 16;
  }

  return png(canvas);
}

export async function png(canvas: HTMLCanvasElement): Promise<Uint8Array> {
  const blob = await new Promise<Blob | null>((done) => canvas.toBlob(done, "image/png"));
  if (!blob) throw new Error("Could not draw the card");
  return new Uint8Array(await blob.arrayBuffer());
}
