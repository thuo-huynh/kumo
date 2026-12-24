import type { Painter } from "./drift";
import { blobsAt, LAP_MS, type Blob } from "./glow";

/** Places looked up along a lap; between two of them the browser goes straight. */
const STOPS = 96;
/** Across, against the square root of the window's area. */
const ACROSS = 0.92;

const place = ({ x, y, swell }: Blob, across: number) =>
  `translate(${x - across / 2}px, ${y - across / 2}px) scale(${swell * 1.08}, ${2 - swell})`;

/** Large, soft gradients moved by the browser: only `transform` changes (ADR-0004). */
export function clouds(box: HTMLElement): Painter {
  let moves: Animation[] = [];
  const clear = () => {
    for (const move of moves) move.cancel();
    moves = [];
    box.replaceChildren();
  };
  return {
    show(u) {
      clear();
      const { clientWidth: width, clientHeight: height } = box;
      const unit = Math.sqrt(width * height);
      const stops = Array.from({ length: STOPS + 1 }, (_, i) => blobsAt(i / STOPS, width, height));
      blobsAt(u, width, height).forEach((blob, i) => {
        const across = unit * ACROSS * blob.size;
        const cloud = document.createElement("div");
        cloud.className = blob.second ? "cloud cloud-2" : "cloud";
        cloud.style.width = cloud.style.height = `${across}px`;
        cloud.style.transform = place(blob, across);
        box.append(cloud);
        if (!cloud.animate) return;
        const move = cloud.animate(
          stops.map((blobs) => ({ transform: place(blobs[i], across) })),
          { duration: LAP_MS, iterations: Infinity },
        );
        move.pause();
        move.currentTime = u * LAP_MS;
        moves.push(move);
      });
    },
    run(rate) {
      for (const move of moves) {
        if (!rate) move.pause();
        else {
          move.playbackRate = rate;
          if (move.playState !== "running") move.play();
        }
      }
    },
    at: () => (Number(moves[0]?.currentTime ?? 0) / LAP_MS) % 1,
    remove: clear,
  };
}
