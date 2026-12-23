import { feed, type Feed } from "./live";
import type { ErrorCode, Transition } from "../lib/api";

export type EngineEvent =
  | "ended"
  | "timeupdate"
  | "loadedmetadata"
  | "durationchange"
  | "playing"
  | "waiting"
  | "error"
  /** The prepared stream took over; the handler is given its URL. */
  | "advanced";

/** What an engine tells; only "advanced" says more than that it happened. */
export type EngineHandler = (url?: string) => void;

/** Audio on this computer, by Kumo's own address. */
export const isOwn = (url: string) => /^(kumo-audio:|http:\/\/kumo-audio\.localhost\/)/.test(url);

/** Audio in a format the WebView has no decoder for; Rust says so in the address. */
export const needsNative = (url: string) => isOwn(url) && url.endsWith("?native");

/** A Station: it never ends, and only the WebView plays it. Rust says so in the address. */
export const isLive = (url: string) => url.endsWith("#live");

export interface AudioEngine {
  load(url: string): void;
  play(): Promise<void>;
  pause(): void;
  seek(sec: number): void;
  setVolume(volume: number): void;
  setMuted(muted: boolean): void;
  getPosition(): number;
  getDuration(): number;
  /** Why the last load or play failed, for the log. */
  getError(): string;
  /** The kind of failure, when the engine can tell. */
  getErrorCode?(): ErrorCode | undefined;
  /** Lets go of the stream, when another engine takes over. */
  release?(): void;
  on(event: EngineEvent, handler: EngineHandler): void;
  /**
   * The stream to carry straight on with when this one ends, or null to take that back.
   * An engine without it just ends.
   */
  /** Plays faster or slower, the pitch staying as it is. */
  setSpeed?(speed: number): void;
  prepare?(url: string | null, transition?: Transition): void;
}

/** HTML5 audio. The WebView streams with HTTP Range requests. */
export class HtmlAudioEngine implements AudioEngine {
  private audio = new Audio();
  private live: Feed | null = null;

  constructor() {
    this.audio.preload = "none";
  }

  load(url: string) {
    this.leave();
    if (isLive(url) && typeof MediaSource !== "undefined") {
      this.live = feed(this.audio, url);
      return;
    }
    this.audio.src = url;
    this.audio.load();
  }

  async play() {
    const live = this.live;
    await live?.ready;
    // Let go of while it was being opened.
    if (live !== this.live) return;
    const before = live?.isPlain();
    await this.audio.play().catch((error) => {
      if (!live || live !== this.live || before === live.isPlain()) throw error;
      return this.audio.play();
    });
  }

  private leave() {
    this.live?.stop();
    this.live = null;
  }

  pause() {
    this.leave();
    this.audio.pause();
  }

  seek(sec: number) {
    this.audio.currentTime = sec;
  }

  setVolume(volume: number) {
    this.audio.volume = volume;
  }

  setMuted(muted: boolean) {
    this.audio.muted = muted;
  }

  setSpeed(speed: number) {
    // `load` puts the rate back to the default one. Pitch is preserved by default.
    this.audio.defaultPlaybackRate = speed;
    this.audio.playbackRate = speed;
  }

  release() {
    this.leave();
    this.audio.removeAttribute("src");
    this.audio.load();
  }

  getPosition() {
    return this.audio.currentTime || 0;
  }

  getDuration() {
    return Number.isFinite(this.audio.duration) ? this.audio.duration : 0;
  }

  getError() {
    const error = this.audio.error;
    return error ? `MediaError ${error.code} ${error.message}`.trim() : "";
  }

  on(event: EngineEvent, handler: () => void) {
    // Not `handler` itself: it would get the DOM event, which the wrappers would take for a URL.
    this.audio.addEventListener(event, () => handler());
  }
}
