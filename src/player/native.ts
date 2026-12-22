import { listen } from "@tauri-apps/api/event";
import { api, toApiError, type ErrorCode } from "../lib/api";
import i18n from "../lib/i18n";
import { toast } from "../stores/ui";
import type { AudioEngine, EngineEvent } from "./engine";
import { emitSpectrum } from "./spectrum";

/** What the Rust engine says, on the "engine" event. */
export interface EngineReport {
  /** Which load or seek it is about. */
  session: number;
  /** "exclusiverefused" is about the output, not the stream: playback carries on. */
  type: EngineEvent | "exclusiverefused" | "spectrum";
  /** With "spectrum": levels from 0 to 1, low bands first. */
  bands?: number[];
  position: number;
  duration: number;
  message?: string;
  code?: ErrorCode;
}

type Subscribe = (handler: (report: EngineReport) => void) => Promise<unknown>;

const subscribe: Subscribe = (handler) => listen<EngineReport>("engine", ({ payload }) => handler(payload));

/**
 * The Rust engine (ADR-0006). Position and duration arrive as events and are kept
 * here, so they can be read at once.
 */
export class NativeAudioEngine implements AudioEngine {
  private handlers = new Map<EngineEvent, () => void>();
  private session = 0;
  private position = 0;
  private duration = 0;
  private volume = 1;
  private muted = false;
  private error = "";
  private code: ErrorCode | undefined;
  /** Commands go one at a time, after the listener is in place. */
  private queue: Promise<unknown>;

  constructor(listenTo: Subscribe = subscribe) {
    this.queue = listenTo((report) => this.receive(report)).catch((error) => this.failed(error));
  }

  private receive(report: EngineReport) {
    if (report.type === "exclusiverefused") return toast(i18n.t("sound.exclusiveRefused"), "error");
    // News about a stream or a position already left behind.
    if (report.session !== this.session) return;
    if (report.type === "spectrum") return emitSpectrum(report.bands ?? []);
    this.position = report.position;
    this.duration = report.duration;
    if (report.type === "error") {
      this.error = report.message ?? "";
      this.code = report.code;
    }
    this.handlers.get(report.type)?.();
  }

  private failed(error: unknown) {
    const failure = toApiError(error);
    this.error = failure.message;
    this.code = failure.code;
    this.handlers.get("error")?.();
  }

  private send(command: () => Promise<void>) {
    const sent = this.queue.then(command);
    this.queue = sent.catch(() => {});
    return sent;
  }

  private run(command: () => Promise<void>) {
    this.send(command).catch((error) => this.failed(error));
  }

  load(url: string) {
    const session = ++this.session;
    this.position = this.duration = 0;
    this.error = "";
    this.code = undefined;
    this.run(() => api.engineLoad(url, session));
  }

  play() {
    return this.send(api.enginePlay);
  }

  pause() {
    this.run(api.enginePause);
  }

  seek(sec: number) {
    const session = ++this.session;
    this.position = sec;
    this.run(() => api.engineSeek(sec, session));
  }

  private sendVolume() {
    const volume = this.muted ? 0 : this.volume;
    this.run(() => api.engineVolume(volume));
  }

  setVolume(volume: number) {
    this.volume = volume;
    this.sendVolume();
  }

  setMuted(muted: boolean) {
    this.muted = muted;
    this.sendVolume();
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

  getErrorCode() {
    return this.code;
  }

  on(event: EngineEvent, handler: () => void) {
    this.handlers.set(event, handler);
  }
}
