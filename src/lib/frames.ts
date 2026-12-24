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
const FRAMES = 24;
/** How often it listens again while something moves. */
const LISTEN_MS = 4000;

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

/** Whether the old beat no longer fits: another frame rate, or its changes have crept near to a frame. */
export function strays(old: Beat, heard: Beat): boolean {
  const frame = heard.step / heard.every;
  const crept = (((heard.phase - old.phase) / frame) % 1 + 1) % 1;
  return old.every !== heard.every || Math.abs(old.step / heard.step - 1) > 0.02 || (heard.every > 1 && Math.min(crept, 1 - crept) > 0.25);
}

let beat: Beat = { step: 1000 / 60, phase: 0, every: 1 };
let listening = false;
let again = 0;
/** What is on the beat now. */
const going = new Set<Travel>();

/** Looks at a few of the screen's frames. Windows changes how many there are: with another screen, and as the user comes and goes. */
export function listen() {
  if (listening) return;
  listening = true;
  const times: number[] = [];
  const see = (now: number) => {
    times.push(now);
    if (times.length <= FRAMES) return void requestAnimationFrame(see);
    listening = false;
    const heard = beatOf(times);
    if (!strays(beat, heard)) return;
    beat = heard;
    for (const move of going) move.go();
  };
  requestAnimationFrame(see);
}

function join(move: Travel) {
  going.add(move);
  again ||= window.setInterval(listen, LISTEN_MS);
}

function leave(move: Travel) {
  going.delete(move);
  if (going.size) return;
  clearInterval(again);
  again = 0;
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
    leave(this);
    move.pause();
    move.currentTime = at * Number(move.effect!.getTiming().duration);
  }

  /** Goes on from this part of the lap, on the beat. */
  go(at = this.at()) {
    const { move, lap } = this;
    if (!move) return;
    join(this);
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
    leave(this);
    move.playbackRate = rate;
    if (move.playState !== "running") move.play();
  }

  end() {
    leave(this);
    this.move?.cancel();
  }
}
