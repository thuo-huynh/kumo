/** The sound of a Station, given to an audio element as it comes, so that it starts at once. */
import { Channel } from "@tauri-apps/api/core";
import { call } from "../lib/api";

export interface Feed {
  /** The element has a source and may be told to play. */
  ready: Promise<void>;
  /** The element was given the address after all, which interrupts its `play()`. */
  isPlain(): boolean;
  stop(): void;
}

/** Gathered before the first sound: a second and a half, or this much if more comes at once. */
const FIRST_MS = 1500;
const FIRST_BYTES = 48 * 1024;
/** No sound found in what came for this long: it is not what the server said it is. */
const PUZZLED_MS = 5000;

export function feed(audio: HTMLAudioElement, url: string): Feed {
  let stopped = false;
  let address = "";
  let buffer: SourceBuffer | null = null;
  let media: MediaSource | null = null;
  let waiting: Uint8Array[] = [];
  let size = 0;
  let since = 0;
  let started = false;
  let ended = false;
  let isPlain = false;

  const leave = () => void call("station_leave").catch(() => {});
  /** The way of old: the element opens the address itself. */
  const plain = () => {
    leave();
    waiting = [];
    buffer = media = null;
    isPlain = true;
    audio.src = url;
    audio.load();
  };
  /** The element finds out by itself what this is. */
  const mistaken = () => {
    if (stopped || !buffer) return;
    plain();
    void audio.play().catch(() => {});
  };
  const pump = () => {
    if (stopped || !buffer || buffer.updating || media?.readyState !== "open") return;
    if (started && !buffer.buffered.length && performance.now() - since > PUZZLED_MS) return mistaken();
    if (!size) {
      // The element then tells that it failed.
      if (ended) media.endOfStream("network");
      return;
    }
    if (!started && !ended && size < FIRST_BYTES && performance.now() - since < FIRST_MS) return;
    started = true;
    const all = new Uint8Array(size);
    let at = 0;
    for (const piece of waiting) {
      all.set(piece, at);
      at += piece.length;
    }
    waiting = [];
    size = 0;
    try {
      buffer.appendBuffer(all);
    } catch {
      // Full, because nothing is heard: this much is missed.
    }
  };

  const open = async () => {
    const pieces = new Channel<ArrayBuffer>();
    pieces.onmessage = (piece) => {
      if (stopped) return;
      if (!piece.byteLength) ended = true;
      since ||= performance.now();
      waiting.push(new Uint8Array(piece));
      size += piece.byteLength;
      pump();
    };
    const mime = await call<string | null>("station_listen", { pieces }).catch(() => null);
    if (stopped) return;
    if (!mime || !MediaSource.isTypeSupported(mime)) {
      return plain();
    }
    media = new MediaSource();
    address = URL.createObjectURL(media);
    const mine = media;
    media.addEventListener("sourceopen", () => {
      URL.revokeObjectURL(address);
      if (stopped || media !== mine) return;
      buffer = mine.addSourceBuffer(mime);
      buffer.addEventListener("updateend", pump);
      buffer.addEventListener("error", mistaken);
      pump();
    });
    audio.src = address;
    audio.load();
  };

  return {
    ready: open(),
    isPlain: () => isPlain,
    stop() {
      stopped = true;
      waiting = [];
      leave();
    },
  };
}
