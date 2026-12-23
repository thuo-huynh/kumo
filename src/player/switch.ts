import type { Transition } from "../lib/api";
import { isLive, isOwn, needsNative, type AudioEngine, type EngineEvent, type EngineHandler } from "./engine";

export type EngineKind = "webview" | "native";

const EVENTS: EngineEvent[] = [
  "ended",
  "timeupdate",
  "loadedmetadata",
  "durationchange",
  "playing",
  "waiting",
  "error",
  "advanced",
];

/**
 * The engine chosen in Settings, behind one `AudioEngine`, so the Player never
 * knows which it has. A change carries the stream and its position across. A file the
 * WebView cannot play goes to the native engine, whatever was chosen.
 */
export class SwitchableEngine implements AudioEngine {
  private engines = new Map<EngineKind, AudioEngine>();
  private handlers = new Map<EngineEvent, EngineHandler[]>();
  private chosen: EngineKind = "webview";
  private kind: EngineKind = "webview";
  private url = "";
  /** What was made ready to follow; another engine has to be told again. */
  private prepared: { url: string; transition?: Transition } | null = null;
  private wantPlay = false;
  private volume = 1;
  private muted = false;
  private speed = 1;

  constructor(private make: Record<EngineKind, () => AudioEngine>) {}

  private get active(): AudioEngine {
    let engine = this.engines.get(this.kind);
    if (!engine) {
      const made = this.make[this.kind]();
      for (const event of EVENTS) {
        // The one switched away from stays quiet.
        made.on(event, (url) => this.engines.get(this.kind) === made && this.emit(event, url));
      }
      this.engines.set(this.kind, made);
      engine = made;
    }
    return engine;
  }

  private emit(event: EngineEvent, url?: string) {
    // The WebView could not play this file after all; the native engine may.
    if (event === "error" && this.kind === "webview" && isOwn(this.url)) return this.change("native");
    if (event === "ended") this.wantPlay = false;
    if (url !== undefined) {
      this.url = url;
      this.prepared = null;
    }
    for (const handler of this.handlers.get(event) ?? []) handler(url);
  }

  /** The engine for `url`: the chosen one, unless only the other can play it. */
  private fit(url: string): EngineKind {
    return needsNative(url) ? "native" : isLive(url) ? "webview" : this.chosen;
  }

  select(kind: EngineKind) {
    if (kind === this.chosen) return;
    this.chosen = kind;
    this.change(this.fit(this.url));
  }

  private change(kind: EngineKind) {
    if (kind === this.kind) return;
    let position = 0;
    const old = this.engines.get(this.kind);
    if (old) {
      position = old.getPosition();
      old.pause();
      if (this.prepared) old.prepare?.(null);
      old.release?.();
    }
    this.kind = kind;
    if (!this.url) return;
    const next = this.active;
    next.setVolume(this.volume);
    next.setMuted(this.muted);
    next.setSpeed?.(this.speed);
    next.load(this.url);
    if (position > 0) next.seek(position);
    if (this.prepared) next.prepare?.(this.prepared.url, this.prepared.transition);
    if (this.wantPlay) next.play().catch(() => this.emit("error"));
  }

  load(url: string) {
    const kind = this.fit(url);
    if (kind !== this.kind) {
      const old = this.engines.get(this.kind);
      if (this.prepared) old?.prepare?.(null);
      old?.pause();
      old?.release?.();
      this.kind = kind;
    }
    this.url = url;
    this.prepared = null;
    const engine = this.active;
    engine.setVolume(this.volume);
    engine.setMuted(this.muted);
    engine.setSpeed?.(this.speed);
    engine.load(url);
  }

  prepare(url: string | null, transition?: Transition): void {
    // An engine only carries on into what it is meant to play.
    if (url !== null && this.kind !== this.fit(url)) return this.prepare(null);
    this.prepared = url === null ? null : { url, transition };
    this.engines.get(this.kind)?.prepare?.(url, transition);
  }

  play() {
    this.wantPlay = true;
    return this.active.play();
  }

  pause() {
    this.wantPlay = false;
    this.engines.get(this.kind)?.pause();
  }

  seek(sec: number) {
    this.active.seek(sec);
  }

  setVolume(volume: number) {
    this.volume = volume;
    this.engines.get(this.kind)?.setVolume(volume);
  }

  setMuted(muted: boolean) {
    this.muted = muted;
    this.engines.get(this.kind)?.setMuted(muted);
  }

  setSpeed(speed: number) {
    this.speed = speed;
    this.engines.get(this.kind)?.setSpeed?.(speed);
  }

  getPosition() {
    return this.engines.get(this.kind)?.getPosition() ?? 0;
  }

  getDuration() {
    return this.engines.get(this.kind)?.getDuration() ?? 0;
  }

  getError() {
    return this.engines.get(this.kind)?.getError() ?? "";
  }

  getErrorCode() {
    return this.engines.get(this.kind)?.getErrorCode?.();
  }

  on(event: EngineEvent, handler: EngineHandler) {
    this.handlers.set(event, [...(this.handlers.get(event) ?? []), handler]);
  }
}
