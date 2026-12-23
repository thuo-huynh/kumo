/** The IPC for the user's own listening data; the rest of the door is in `api.ts`. */
import type { Tone } from "./reorder";
import { call, type Playlist, type Track } from "./api";
import type { Play } from "../player/listen";
import type { QueueState } from "./queue";

export interface SavedQueue {
  id: string;
  active: boolean;
  positionSec: number;
  state: QueueState;
}

export interface Stats {
  plays: number;
  listenedSec: number;
  tracks: { track: Track; plays: number }[];
  artists: { name: string; id?: string; plays: number }[];
  albums: { title: string; browseId?: string; thumbnailUrl?: string; plays: number }[];
  /** Monday first, then the hour of the day. */
  heatmap: number[][];
  years: number[];
}

export type Rule =
  | { kind: "liked"; value: boolean }
  | { kind: "plays"; op: "atLeast" | "atMost"; count: number; days: number | null }
  | { kind: "artist"; name: string; exclude: boolean }
  | { kind: "bpm"; min: number; max: number };

export interface RulePlaylist {
  id: string;
  name: string;
  rules: Rule[];
}

export interface SmartList {
  id: string;
  /** The time of day a daylist is for. */
  part: string | null;
  tracks: Track[];
}

/** Fired as a restore starts, and if it fails: what is in memory must not be written over it. */
export const RESTORING = "kumo:restoring";
export const RESTORE_FAILED = "kumo:restore-failed";
/** Fired after a backup replaced the database, so what is in memory is loaded again. */
export const RESTORED = "kumo:restored";

/** Fired after a listen is written, so open views can load it. */
export const HISTORY_CHANGED = "kumo:history";

export const dataApi = {
  tones: (videoIds: string[]) => call<Tone[]>("analysis_get", { videoIds }),
  runAnalysis: (videoIds: string[]) => call<void>("analysis_run", { videoIds }),
  stopAnalysis: () => call<void>("analysis_stop"),
  smartLists: () => call<{ lists: SmartList[]; discovery: boolean }>("smart_lists_list"),
  discovery: () => call<Track[]>("smart_lists_discovery"),
  saveSmartList: (name: string, tracks: Track[]) => call<Playlist>("smart_lists_save", { name, tracks }),
  rulePlaylists: () => call<RulePlaylist[]>("rules_list").then((all) => all ?? []),
  rulePage: (id: string) => call<{ playlist: RulePlaylist; tracks: Track[] }>("rules_get", { id }),
  saveRules: (id: string | null, name: string, rules: Rule[]) => call<string>("rules_save", { id, name, rules }),
  deleteRules: (id: string) => call<void>("rules_delete", { id }),
  saveYearCard: (png: Uint8Array) => call<string>("stats_save_card", { png: Array.from(png) }),
  stats: (from: number | null, to: number | null) => call<Stats>("stats_get", { from, to }),
  loadQueues: () => call<SavedQueue[]>("queues_load").then((saved) => saved ?? []),
  saveQueues: (queues: SavedQueue[]) => call<void>("queues_save", { queues }),
  saveQueuePosition: (id: string, positionSec: number) => call<void>("queues_position", { id, positionSec }),
  recordPlay: (play: Play) =>
    call<void>("history_record", { play }).then(
      () => void window.dispatchEvent(new Event(HISTORY_CHANGED)),
      () => {},
    ),
  /** Null when no file was picked. */
  importHistory: () => call<{ added: number; known: number; skipped: string[] } | null>("history_import"),
  clearHistory: (from: number | null, to: number | null) => call<void>("history_clear", { from, to }),
  privateSession: () => call<boolean>("history_private_get").then((on) => on === true),
  setPrivateSession: (on: boolean) => call<void>("history_private_set", { on }),
};
