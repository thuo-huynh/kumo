/** The IPC for the user's own listening data; the rest of the door is in `api.ts`. */
import type { Tone } from "./reorder";
import { call, type Playlist, type Track } from "./api";
import type { Blend } from "../player/jamState";
import type { Play } from "../player/listen";
import type { QueueState } from "./queue";

export interface SavedQueue {
  id: string;
  active: boolean;
  positionSec: number;
  state: QueueState & { name?: string };
}

export interface Stats {
  plays: number;
  listenedSec: number;
  tracks: { track: Track; plays: number }[];
  artists: { name: string; id?: string; thumbnailUrl?: string; plays: number }[];
  albums: { title: string; browseId?: string; thumbnailUrl?: string; plays: number }[];
  /** Monday first, then the hour of the day. */
  heatmap: number[][];
  years: number[];
  /** Only days with something in them, `yyyy-mm-dd` by the user's clock. */
  days: { date: string; plays: number; listenedSec: number }[];
  streaks: { longest: number; from: string | null; to: string | null; current: number };
  differentTracks: number;
  differentArtists: number;
}

export type HistorySource = "youtube" | "local" | "imported";

export interface Heard {
  track: Track;
  startedAt: number;
  listenedSec: number;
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
  /** What these rules would match, before they are saved. */
  rulesPreview: (rules: Rule[]) => call<Track[]>("rules_preview", { rules }).then((all) => all ?? []),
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
  historyPage: (asked: { before: [number, string] | null; query: string; source: HistorySource | null }) =>
    call<Heard[]>("history_page", { asked }).then((page) => page ?? []),
  exportHistory: (from: number | null, to: number | null) => call<string>("stats_export", { from, to }),
  /** Writes this side's taste for a friend to blend with. */
  exportTaste: (name: string) => call<string>("blend_export", { name }),
  /** Null when no file was picked. `name` is this side's on the Blend. */
  importTaste: (name: string) => call<Blend | null>("blend_import", { name }),
  searches: () => call<string[]>("searches_list").then((found) => found ?? []),
  addSearch: (query: string) => call<void>("searches_add", { query }),
  /** Without a query, all of them. */
  forgetSearch: (query?: string) => call<void>("searches_forget", { query: query ?? null }),
  clearHistory: (from: number | null, to: number | null) => call<void>("history_clear", { from, to }),
  privateSession: () => call<boolean>("history_private_get").then((on) => on === true),
  setPrivateSession: (on: boolean) => call<void>("history_private_set", { on }),
};
