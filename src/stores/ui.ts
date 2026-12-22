import { create } from "zustand";
import type { Track } from "../lib/api";

export interface Toast {
  id: number;
  text: string;
  tone: "info" | "error";
}

let nextId = 1;

export const useUi = create(() => ({
  toasts: [] as Toast[],
  queueOpen: false,
  nowPlaying: false,
  /** The Track waiting for the "add to Library playlist" dialog. */
  addingTrack: null as Track | null,
}));

export function toast(text: string, tone: Toast["tone"] = "info") {
  const id = nextId++;
  useUi.setState((s) => ({ toasts: [...s.toasts.slice(-2), { id, text, tone }] }));
  setTimeout(() => useUi.setState((s) => ({ toasts: s.toasts.filter((t) => t.id !== id) })), 4000);
}
