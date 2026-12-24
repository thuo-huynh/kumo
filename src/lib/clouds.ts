import type { Painter } from "./drift";
import { blobsAt } from "./glow";

/** Across, against the square root of the window's area. */
const ACROSS = 0.92;

/** Large, soft gradients, each a layer of its own: only `transform` changes (ADR-0004). */
export function clouds(box: HTMLElement): Painter {
  let width = 0;
  let height = 0;
  let across: number[] = [];
  const all = blobsAt(0, 0, 0).map((blob) => {
    const cloud = document.createElement("div");
    cloud.className = blob.second ? "cloud cloud-2" : "cloud";
    return cloud;
  });
  box.replaceChildren(...all);
  return {
    fit() {
      ({ clientWidth: width, clientHeight: height } = box);
      across = blobsAt(0, width, height).map((blob) => Math.sqrt(width * height) * ACROSS * blob.size);
      all.forEach((cloud, i) => (cloud.style.width = cloud.style.height = `${across[i]}px`));
    },
    show(u) {
      blobsAt(u, width, height).forEach(({ x, y, swell }, i) => {
        const half = across[i] / 2;
        all[i].style.transform = `translate(${x - half}px, ${y - half}px) scale(${swell * 1.08}, ${2 - swell})`;
      });
    },
    remove: () => box.replaceChildren(),
  };
}
