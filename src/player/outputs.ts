/**
 * Where the sound comes out. The Player only ever sees one `AudioEngine`; this one passes
 * it to the engine in use, so moving to a phone and back keeps the Track and the position.
 */
import type { Transition } from "../lib/api";
import type { AudioEngine, EngineEvent, EngineHandler } from "./engine";

const EVENTS: EngineEvent[] = ["ended", "timeupdate", "loadedmetadata", "durationchange", "playing", "waiting", "error", "advanced"];

export class OutputEngine implements AudioEngine {
  private active: AudioEngine;
  private handlers = new Map<EngineEvent, EngineHandler[]>();
  private attached = new WeakSet<AudioEngine>();
  private url = "";
  /** What was made ready to follow; a new engine has to be told again. */
  private prepared: { url: string; transition?: Transition } | null = null;
  private wanted = false;
  private volume = 1;
  private muted = false;
  private speed = 1;

  constructor(private local: AudioEngine) {
    this.active = local;
    this.attach(local);
  }

  private attach(engine: AudioEngine) {
    if (this.attached.has(engine)) return;
    this.attached.add(engine);
    for (const event of EVENTS) engine.on(event, (url) => engine === this.active && this.emit(event, url));
  }

  private emit(event: EngineEvent, url?: string) {
    if (url !== undefined) {
      this.url = url;
      this.prepared = null;
    }
    for (const handler of this.handlers.get(event) ?? []) handler(url);
  }

  /** Moves playback to `next`, or back to this computer when omitted. */
  use(next: AudioEngine = this.local) {
    if (next === this.active) return;
    const position = this.active.getPosition();
    this.active.pause();
    if (this.prepared) this.active.prepare?.(null);
    this.attach(next);
    this.active = next;
    next.setVolume(this.volume);
    next.setMuted(this.muted);
    if (this.speed !== 1) next.setSpeed?.(this.speed);
    if (!this.url) return;
    next.load(this.url);
    if (position > 0) next.seek(position);
    if (this.prepared) next.prepare?.(this.prepared.url, this.prepared.transition);
    if (this.wanted) next.play().catch(() => this.emit("error"));
  }

  /** Whether the sound comes out of this computer. */
  isHere() {
    return this.active === this.local;
  }

  /** Comes back to this computer, but only if `engine` is where the sound is. */
  leave(engine: AudioEngine) {
    if (this.active === engine) this.use();
  }

  load(url: string) {
    this.url = url;
    this.prepared = null;
    this.active.load(url);
  }
  prepare(url: string | null, transition?: Transition) {
    this.prepared = url === null ? null : { url, transition };
    this.active.prepare?.(url, transition);
  }
  play() {
    this.wanted = true;
    return this.active.play();
  }
  pause() {
    this.wanted = false;
    this.active.pause();
  }
  seek(sec: number) {
    this.active.seek(sec);
  }
  setSpeed(speed: number) {
    if (speed === this.speed) return;
    this.speed = speed;
    this.local.setSpeed?.(speed);
    if (this.active !== this.local) this.active.setSpeed?.(speed);
  }
  setVolume(volume: number) {
    this.volume = volume;
    this.active.setVolume(volume);
  }
  setMuted(muted: boolean) {
    this.muted = muted;
    this.active.setMuted(muted);
  }
  getPosition() {
    return this.active.getPosition();
  }
  getDuration() {
    return this.active.getDuration();
  }
  getError() {
    return this.active.getError();
  }
  getErrorCode() {
    return this.active.getErrorCode?.();
  }
  on(event: EngineEvent, handler: EngineHandler) {
    this.handlers.set(event, [...(this.handlers.get(event) ?? []), handler]);
  }
}

export type DeskAudio =
  | { type: "load"; loadId: number; url: string }
  | { type: "play" }
  | { type: "pause" }
  | { type: "seek"; position: number }
  | { type: "volume"; volume: number; muted: boolean }
  | { type: "speed"; speed: number };

export interface AudioReport {
  loadId: number;
  event: EngineEvent;
  position: number;
  duration: number;
}

/** An audio output driven through Rust: a paired phone, or a cast device. */
export class RemoteEngine implements AudioEngine {
  /** Starts from the clock, so a report from before a reload never matches. */
  private loadId = Date.now();
  private position = 0;
  private duration = 0;
  private volume = 1;
  private muted = false;
  private error = "";
  private handlers = new Map<EngineEvent, () => void>();

  constructor(
    private send: (message: DeskAudio) => Promise<void>,
    private failure = "The phone could not play this audio",
  ) {}

  private post(message: DeskAudio) {
    this.send(message).catch((error) => {
      this.error = String((error as { message?: string })?.message ?? error);
      this.handlers.get("error")?.();
    });
  }

  report(report: AudioReport) {
    if (report.loadId !== this.loadId) return;
    this.position = report.position;
    this.duration = report.duration;
    if (report.event === "error") this.error = this.failure;
    this.handlers.get(report.event)?.();
  }

  load(url: string) {
    this.loadId += 1;
    this.position = 0;
    this.duration = 0;
    this.error = "";
    this.post({ type: "load", loadId: this.loadId, url });
  }
  async play() {
    this.post({ type: "play" });
  }
  pause() {
    this.post({ type: "pause" });
  }
  seek(sec: number) {
    this.position = sec;
    this.post({ type: "seek", position: sec });
  }
  setVolume(volume: number) {
    this.volume = volume;
    this.post({ type: "volume", volume, muted: this.muted });
  }
  setMuted(muted: boolean) {
    this.muted = muted;
    this.post({ type: "volume", volume: this.volume, muted });
  }
  setSpeed(speed: number) {
    this.post({ type: "speed", speed });
  }
  getPosition() {
    return this.position;
  }
  getDuration() {
    return this.duration;
  }
  getError() {
    return this.error;
  }
  on(event: EngineEvent, handler: () => void) {
    this.handlers.set(event, handler);
  }
}
