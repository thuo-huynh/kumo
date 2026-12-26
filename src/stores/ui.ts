import { create } from "zustand";
import type { Track } from "../lib/api";

export interface Toast {
  id: number;
  text: string;
  tone: "info" | "error";
  /** One thing to do about it, such as taking it back. */
  action?: ToastAction;
}

export interface ToastAction {
  label: string;
  run: () => unknown;
}

let nextId = 1;

export type MiniSize = "strip" | "square" | "wide";

export const useUi = create(() => ({
  toasts: [] as Toast[],
  queueOpen: false,
  nowPlaying: false,
  /** The full-screen Visualizer is open, over Now Playing. */
  visualizer: false,
  palette: false,
  /** The Jam dialog. */
  jam: false,
  /** The code of an invite opened outside Kumo, for the user to say yes to. */
  jamCode: "",
  /** What Now Playing shows beside the cover. "lyrics" is also the first tab of what is spoken. */
  nowTab: "lyrics" as "lyrics" | "queue" | "video" | "chapters" | "transcript" | "notes",
  /** The Track whose menu is open at the pointer. */
  trackMenu: null as { track: Track; x: number; y: number } | null,
  mini: null as MiniSize | null,
  /** The Track waiting for the "add to Library playlist" dialog. */
  addingTrack: null as Track | null,
  /** The Track whose audio is being changed. */
  sourceTrack: null as Track | null,
  creditsTrack: null as Track | null,
  /** The song "About this song" tells of. */
  aboutTrack: null as Track | null,
  /** The local file whose tags are being edited. */
  taggingId: null as string | null,
}));

export function toast(text: string, tone: Toast["tone"] = "info", action?: ToastAction) {
  const id = nextId++;
  useUi.setState((s) => {
    // The same notice again replaces the one showing. Each action is its own, so those stay.
    const others = s.toasts.filter((old) => old.action || action || old.text !== text || old.tone !== tone);
    return { toasts: [...others.slice(-2), { id, text, tone, action }] };
  });
}

export const dismissToast = (id: number) => useUi.setState((s) => ({ toasts: s.toasts.filter((t) => t.id !== id) }));
