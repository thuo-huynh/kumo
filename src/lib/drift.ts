import { onFrame } from "./frames";
import { coast, LAP_MS } from "./glow";

/** One way of drawing the blobs. */
export interface Painter {
  /** Takes the size of the window again. */
  fit(): void;
  /** Draws them at this part of a lap. */
  show(u: number): void;
  remove(): void;
}

/** The clock of the blobs. It asks for frames only while they move. */
export class Drift {
  private u = 0;
  private rate = 0;
  private playing = false;
  private held = true;
  private painter: Painter | null = null;
  private stop: (() => void) | null = null;

  /** Another painter goes on from where the last one was. */
  use(painter: Painter | null) {
    this.painter?.remove();
    this.painter = painter;
    this.again();
    this.wake();
  }

  /** Held is an instant stop, for when nobody sees it; otherwise it eases to a stand and back. */
  set(playing: boolean, held: boolean) {
    this.playing = playing;
    this.held = held;
    if (held) this.rate = playing ? 1 : 0;
    this.wake();
  }

  /** Lays the blobs out again, as after a new window size. */
  again() {
    this.painter?.fit();
    this.painter?.show(this.u);
  }

  private wake() {
    const moves = !!this.painter && !this.held && (this.playing || this.rate > 0);
    if (moves) this.stop ??= onFrame(this.step);
    else {
      this.stop?.();
      this.stop = null;
    }
  }

  private step = (ms: number) => {
    this.rate = coast(this.rate, this.playing, ms);
    this.u = (this.u + (ms * this.rate) / LAP_MS) % 1;
    this.painter?.show(this.u);
    this.wake();
  };
}
