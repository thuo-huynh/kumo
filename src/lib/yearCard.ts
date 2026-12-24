/** A year of listening as one square picture, in the current Accent. */
import { drawCover, image, png } from "./shareCard";
import { coverUrl } from "./api";
import type { Stats } from "./data";

const SIZE = 1080;
const PAD = 80;
const TOP = 5;

export interface CardLabels {
  title: string;
  plays: string;
  time: string;
  listened: string;
  tracks: string;
  artists: string;
}

export async function yearCard(stats: Stats, labels: CardLabels): Promise<Uint8Array> {
  const canvas = document.createElement("canvas");
  canvas.width = canvas.height = SIZE;
  const context = canvas.getContext("2d");
  if (!context) throw new Error("No canvas");

  const style = getComputedStyle(document.documentElement);
  const font = style.getPropertyValue("--k-font-ui") || "sans-serif";
  const accent = style.getPropertyValue("--k-accent-base");
  context.fillStyle = style.getPropertyValue("--k-bg-base");
  context.fillRect(0, 0, SIZE, SIZE);
  context.globalAlpha = 0.18;
  context.fillStyle = accent;
  context.fillRect(0, 0, SIZE, SIZE);
  context.globalAlpha = 1;

  const text = (value: string, x: number, y: number, size: number, weight: number, color = style.getPropertyValue("--k-fg-primary"), width = SIZE - x - PAD) => {
    context.font = `${weight} ${size}px ${font}`;
    context.fillStyle = color;
    context.fillText(value, x, y, width);
  };
  context.textBaseline = "middle";
  text(labels.title, PAD, PAD + 40, 72, 800);
  text(String(stats.plays), PAD, 260, 96, 800, accent, 440);
  text(labels.plays, PAD, 330, 30, 400);
  text(labels.time, SIZE / 2, 260, 56, 800, accent);
  text(labels.listened, SIZE / 2, 330, 30, 400);

  const top = stats.tracks[0]?.track;
  const cover = top?.thumbnailUrl ? await image(coverUrl(top.thumbnailUrl, 226)) : null;
  if (cover) drawCover(context, cover, SIZE - PAD - 120, PAD - 20, 120);

  const list = (title: string, names: string[], y: number) => {
    text(title, PAD, y, 34, 700, accent);
    names.slice(0, TOP).forEach((name, i) => text(`${i + 1}. ${name}`, PAD, y + 54 * (i + 1), 32, 400));
  };
  list(labels.tracks, stats.tracks.map((x) => x.track.title), 420);
  list(labels.artists, stats.artists.map((x) => x.name), 750);
  return png(canvas);
}
