/** What is kept on this computer, and what can be played without a network. */
import { listen } from "@tauri-apps/api/event";
import { create } from "zustand";
import { call, toApiError, type Track } from "./api";
import { isSpotify, isYoutube } from "./origin";
import { isSpoken } from "./shows";

/** Bytes on the disk, by kind. */
export interface Usage {
  downloads: number;
  cache: number;
  covers: number;
  dir: string;
}

export interface Download {
  track: Track;
  state: "waiting" | "done" | "failed";
  bytes: number;
  total: number | null;
  error: string | null;
  /** Kept by a playlist or album, not only by itself. */
  byList: boolean;
}

export interface KeptList {
  owner: string;
  name: string;
}

export const downloadsApi = {
  list: () => call<Download[]>("downloads_list").then((all) => all ?? []),
  offline: () => call<string[]>("downloads_offline").then((ids) => ids ?? []),
  add: (tracks: Track[]) => call<void>("downloads_add", { tracks }),
  remove: (ids: string[]) => call<void>("downloads_remove", { ids }),
  retry: (id: string | null) => call<void>("downloads_retry", { id }),
  lists: () => call<KeptList[]>("downloads_lists").then((all) => all ?? []),
  keepList: (owner: string, name: string, tracks: Track[]) =>
    call<void>("downloads_keep_list", { owner, name, tracks }),
  releaseList: (owner: string) => call<void>("downloads_release_list", { owner }),
  clear: () => call<void>("downloads_clear"),
  usage: () => call<Usage>("downloads_usage"),
  clearCache: () => call<void>("song_cache_clear"),
  pickFolder: () => call<string | null>("pick_folder"),
};

/** How long Kumo believes there is no network after a Track could not be reached. */
const LOST_MS = 30_000;

export const useDownloads = create(() => ({
  downloads: {} as Record<string, Download>,
  /** Newest first. */
  order: [] as string[],
  lists: [] as KeptList[],
  /** Tracks that play without a network. */
  playable: new Set<string>(),
  offline: typeof navigator !== "undefined" && navigator.onLine === false,
}));

export async function loadDownloads() {
  const [all, lists, playable] = await Promise.all([
    downloadsApi.list(),
    downloadsApi.lists(),
    downloadsApi.offline(),
  ]).catch(() => [[], [], []] as [Download[], KeptList[], string[]]);
  useDownloads.setState({
    downloads: Object.fromEntries(all.map((d) => [d.track.videoId, d])),
    order: all.map((d) => d.track.videoId),
    lists,
    playable: new Set(playable),
  });
}

/** Playing this needs a network that is not there. */
export function needsNetwork(track: Track, state = useDownloads.getState()) {
  return state.offline && !track.videoId.startsWith("local:") && !state.playable.has(track.videoId);
}

let back: ReturnType<typeof setTimeout> | undefined;

/** `false` after the network failed; it is tried again a little later. */
export function networkSeen(works: boolean) {
  clearTimeout(back);
  const offline = !works || navigator.onLine === false;
  if (offline !== useDownloads.getState().offline) useDownloads.setState({ offline });
  if (!works) back = setTimeout(() => networkSeen(true), LOST_MS);
}

/** Resolves through `resolve`, and learns from it whether there is a network. */
export function watchNetwork<T extends { url: string }>(resolve: (id: string, fresh?: boolean) => Promise<T>) {
  return async (id: string, fresh?: boolean) => {
    try {
      const stream = await resolve(id, fresh);
      // Kumo's own addresses say nothing about the network.
      if (stream.url.startsWith("https:")) networkSeen(true);
      return stream;
    } catch (error) {
      if (toApiError(error).code === "network") networkSeen(false);
      throw error;
    }
  };
}

export function connectDownloads() {
  void loadDownloads();
  void listen("downloads", () => void loadDownloads());
  void listen<{ videoId: string; bytes: number; total: number | null }>("download-progress", ({ payload }) => {
    const { downloads } = useDownloads.getState();
    const known = downloads[payload.videoId];
    if (known) useDownloads.setState({ downloads: { ...downloads, [payload.videoId]: { ...known, ...payload } } });
  });
  window.addEventListener("online", () => networkSeen(true));
  window.addEventListener("offline", () => networkSeen(false));
}

export const canDownload = (track: Track) =>
  isYoutube(track.videoId) || isSpotify(track.videoId) || isSpoken(track.videoId);

export function formatBytes(bytes: number) {
  const units = ["B", "KB", "MB", "GB", "TB"];
  let size = bytes;
  let unit = 0;
  while (size >= 1000 && unit < units.length - 1) {
    size /= 1024;
    unit++;
  }
  return `${unit > 1 && size < 100 ? size.toFixed(1) : Math.round(size)} ${units[unit]}`;
}
