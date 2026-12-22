import type { ErrorCode } from "../lib/api";

export type EngineEvent =
  | "ended"
  | "timeupdate"
  | "loadedmetadata"
  | "durationchange"
  | "playing"
  | "waiting"
  | "error";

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
  on(event: EngineEvent, handler: () => void): void;
}

/** HTML5 audio. The WebView streams with HTTP Range requests; nothing is written to disk. */
export class HtmlAudioEngine implements AudioEngine {
  private audio = new Audio();

  constructor() {
    this.audio.preload = "none";
  }

  load(url: string) {
    this.audio.src = url;
    this.audio.load();
  }

  play() {
    return this.audio.play();
  }

  pause() {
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
    this.audio.addEventListener(event, handler);
  }
}
