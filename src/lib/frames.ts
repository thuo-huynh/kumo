/**
 * One clock for everything that moves for as long as music plays. Whatever moves makes the browser
 * put the whole window together again, so all of it moves in the same frames, and in no more of them
 * than look smooth: about 60 a second, always the same number of the screen's frames apart (ADR-0004).
 */

/** Just over two frames of a 164 Hz screen, which makes it every third; 60, 75 and 144 Hz come out at 60, 75 and 72. */
const LEAST_MS = 13;
/** After a pause nothing jumps ahead. */
const MOST_MS = 100;

type Step = (ms: number) => void;

const steps = new Set<Step>();
let frame = 0;
let last = 0;

function tick(now: number) {
  const passed = now - last;
  if (passed >= LEAST_MS) {
    last = now;
    for (const step of [...steps]) if (steps.has(step)) step(Math.min(passed, MOST_MS));
  }
  frame = steps.size ? requestAnimationFrame(tick) : 0;
}

/** Calls `step` with the time that passed, frame after frame, until what it returns is called. */
export function onFrame(step: Step): () => void {
  steps.add(step);
  if (!frame) {
    last = performance.now();
    frame = requestAnimationFrame(tick);
  }
  return () => {
    steps.delete(step);
    if (steps.size) return;
    cancelAnimationFrame(frame);
    frame = 0;
  };
}
