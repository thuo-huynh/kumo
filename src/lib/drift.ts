import { listen, turn } from "./frames";
import { coast } from "./glow";

/** One way of drawing the blobs. */
export interface Painter {
  /** Draws them at this part of a lap. */
  show(u: number): void;
  /** For what the browser moves by itself: go on at this speed, 0 being a stand. Without it, `show` is called every frame. */
  run?(rate: number): void;
  /** And where that has got to. */
  at?(): number;
  remove(): void;
}

/** The clock of the blobs. It asks for frames only while something changes that the browser cannot do alone. */
export class Drift {
  private u = 0;
  private rate = 0;
  private playing = false;
  private held = true;
  private painter: Painter | null = null;
  private frame = 0;
  private last = 0;
  private turned = 0;

  /** `lap` is how long one takes now, in ms. */
  constructor(private lap: () => number) {}

  /** Another painter goes on from where the last one was. */
  use(painter: Painter | null) {
    this.settle();
    this.painter?.remove();
    this.painter = painter;
    painter?.show(this.u);
    this.wake();
  }

  /** Held is an instant stop, for when nobody sees it; otherwise it eases to a stand and back. */
  set(playing: boolean, held: boolean) {
    this.settle();
    this.playing = playing;
    this.held = held;
    if (held) {
      this.rate = playing ? 1 : 0;
      this.painter?.run?.(0);
    }
    this.wake();
  }

  /** Lays the blobs out again, as after a new window size or another length of the lap. */
  again() {
    this.settle();
    this.painter?.show(this.u);
    this.wake();
  }

  private settle() {
    cancelAnimationFrame(this.frame);
    this.frame = 0;
    this.u = (this.painter?.at?.() ?? this.u) % 1;
  }

  private wake() {
    if (this.held || !this.painter) return;
    listen();
    if (this.rate) this.painter.run?.(this.rate);
    if (!this.busy()) return;
    this.last = performance.now();
    this.frame = requestAnimationFrame(this.tick);
  }

  private busy() {
    return this.rate !== (this.playing ? 1 : 0) || (this.rate > 0 && !this.painter?.run);
  }

  private tick = (now: number) => {
    if (turn(now) !== this.turned) {
      this.turned = turn(now);
      // The first frame can be from before it was asked for.
      const ms = Math.min(Math.max(now - this.last, 0), 100);
      this.last = now;
      this.rate = coast(this.rate, this.playing, ms);
      if (this.painter?.run) this.painter.run(this.rate);
      else {
        this.u = (this.u + (ms * this.rate) / this.lap()) % 1;
        this.painter?.show(this.u);
      }
    }
    if (this.busy()) this.frame = requestAnimationFrame(this.tick);
    else this.settle();
  };
}
