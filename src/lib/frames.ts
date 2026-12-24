/**
 * One beat for everything that moves for as long as music plays.
 *
 * Whatever moves makes the browser put the whole window together again, and on a fast screen that
 * is what costs the most. So all of it moves on the same beat of about 60 a second, which is every
 * so many of the screen's frames. The browser still moves things by itself: in steps on the beat
 * instead of at every frame, and without JavaScript, which would cost as much again (ADR-0029).
 */

export interface Beat {
  /** From one to the next, in ms. */
  step: number;
  /** When one of them is, on the document's timeline: halfway between two frames, so that neither can be missed. */
  phase: number;
  /** So many frames of the screen. At one, there is nothing to skip. */
  every: number;
}

/** About 60 a second. */
const WANTED_MS = 16;
const FRAMES = 60;

/** The beat for a screen that showed frames at these times. */
export function beatOf(times: number[]): Beat {
  const gaps = times.slice(1).map((time, i) => time - times[i]);
  const middle = [...gaps].sort((a, b) => a - b)[gaps.length >> 1];
  // Not those where a frame was missed.
  const even = gaps.filter((gap) => gap < middle * 1.5);
  const frame = even.reduce((sum, gap) => sum + gap, 0) / even.length;
  const every = Math.max(1, Math.round(WANTED_MS / frame));
  return { step: every * frame, phase: times[times.length - 1] - frame / 2, every };
}

let beat: Beat = { step: 1000 / 60, phase: 0, every: 1 };
let measured = -Infinity;
const going = new Set<Travel>();

/** Looks at the screen's frames for about half a second. A window can be taken to another screen, so it does so again later. */
export function listen() {
  if (performance.now() - measured < 60_000) return;
  measured = performance.now();
  const times: number[] = [];
  const see = (now: number) => {
    times.push(now);
    if (times.length <= FRAMES) requestAnimationFrame(see);
    else {
      beat = beatOf(times);
      for (const move of going) move.go();
    }
  };
  requestAnimationFrame(see);
}

/** Which beat it is, for what has to be drawn by hand. */
export const turn = (now: number) => (beat.every === 1 ? now : Math.floor((now - beat.phase) / beat.step));

/** When a lap that is `done` by `now` has to have started for its steps to fall on the beat; never later than `now`. */
export function startOn({ step, phase }: Beat, now: number, done: number): number {
  return phase + Math.floor((now - done - phase) / step) * step;
}

/** Something the browser moves around and around. */
export class Travel {
  private move: Animation | null;

  constructor(
    element: Element,
    keyframes: Keyframe[],
    private lap: number,
  ) {
    this.move = element.animate?.(keyframes, { duration: lap, iterations: Infinity }) ?? null;
    this.move?.pause();
  }

  /** The part of the lap that is done. */
  at(): number {
    const { move } = this;
    return move ? (Number(move.currentTime ?? 0) / Number(move.effect!.getTiming().duration)) % 1 : 0;
  }

  /** Stands at this part of the lap. */
  stand(at = this.at()) {
    const { move } = this;
    if (!move) return;
    going.delete(this);
    move.pause();
    move.currentTime = at * Number(move.effect!.getTiming().duration);
  }

  /** Goes on from this part of the lap, on the beat. */
  go(at = this.at()) {
    const { move, lap } = this;
    if (!move) return;
    going.add(this);
    move.playbackRate = 1;
    const now = Number(document.timeline.currentTime ?? 0);
    if (beat.every === 1) {
      move.effect!.updateTiming({ duration: lap, easing: "linear" });
      move.currentTime = at * lap;
      move.play();
      return;
    }
    const steps = Math.max(1, Math.round(lap / beat.step));
    const duration = steps * beat.step;
    move.effect!.updateTiming({ duration, easing: `steps(${steps})` });
    move.startTime = startOn(beat, now, at * duration);
  }

  /** At another speed, on the way to a stand or back; not on the beat. */
  ease(rate: number) {
    const { move } = this;
    if (!move) return;
    going.delete(this);
    move.playbackRate = rate;
    if (move.playState !== "running") move.play();
  }

  end() {
    going.delete(this);
    this.move?.cancel();
  }
}
