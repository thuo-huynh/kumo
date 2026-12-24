import type { Painter } from "./drift";
import { Travel } from "./frames";
import { blobsAt, LAP, type Blob } from "./glow";

/** Places looked up along a lap; between two of them the browser goes straight. */
const STOPS = 96;
/** Across, against the square root of the window's area. */
const ACROSS = 0.92;

const place = ({ x, y, swell }: Blob, across: number) =>
  `translate(${x - across / 2}px, ${y - across / 2}px) scale(${swell * 1.08}, ${2 - swell})`;

/** Large, soft gradients moved by the browser: only `transform` changes (ADR-0004). */
export function clouds(box: HTMLElement): Painter {
  let moves: Travel[] = [];
  let lap = LAP.normal * 1000;
  const clear = () => {
    for (const move of moves) move.end();
    moves = [];
    box.replaceChildren();
  };
  return {
    pace: (ms) => void (lap = ms),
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
        const move = new Travel(
          cloud,
          stops.map((blobs) => ({ transform: place(blobs[i], across) })),
          lap,
        );
        move.stand(u);
        moves.push(move);
      });
    },
    run(rate) {
      const at = moves[0]?.at();
      for (const move of moves) {
        if (!rate) move.stand();
        else if (rate === 1) move.go(at);
        else move.ease(rate);
      }
    },
    at: () => moves[0]?.at() ?? 0,
    remove: clear,
  };
}
