/** Music files on this computer. */
import { listen } from "@tauri-apps/api/event";
import { useQuery, useQueryClient } from "@tanstack/react-query";
import { useEffect } from "react";
import { call, type AlbumSummary, type Track } from "./api";

export interface LocalInfo {
  title: string;
  artists: string[];
  album: string | null;
  albumArtist: string | null;
  year: number | null;
  genre: string | null;
  trackNo: number | null;
  discNo: number | null;
  durationSec: number;
  mime: string;
  cover: boolean;
}

export interface LocalFile {
  track: Track;
  path: string;
  /** The folder the user added, and where in it the file is. */
  folder: string;
  dir: string;
  info: LocalInfo;
  /** Why it cannot be used. */
  error: string | null;
}

export interface Local {
  folders: { path: string; missing: boolean }[];
  files: LocalFile[];
}

export interface TagEdit extends Omit<LocalInfo, "durationSec" | "mime" | "cover"> {
  /** Another picture; absent keeps the one there is. */
  cover: number[] | null;
  removeCover: boolean;
}

export const localApi = {
  list: () => call<Local | null>("local_list").then((l) => l ?? { folders: [], files: [] }),
  addFolder: () => call<boolean>("local_add_folder"),
  removeFolder: (path: string) => call<void>("local_remove_folder", { path }),
  rescan: () => call<void>("local_rescan"),
  edit: (id: string, edit: TagEdit) => call<void>("local_edit", { id, edit }),
  search: (query: string) => call<Track[] | null>("library_search", { query }).then((found) => found ?? []),
};

/** What is in the folders; follows the scans Rust makes. */
export function useLocal() {
  const client = useQueryClient();
  useEffect(() => {
    const stop = listen<boolean>("local-scanning", ({ payload }) => {
      // Playlists hold some of these Tracks too, and their tags may be new.
      if (!payload) void client.invalidateQueries({ queryKey: ["library"] });
    });
    return () => void stop.then((off) => off());
  }, [client]);
  return useQuery({ queryKey: ["library", "local"], queryFn: localApi.list });
}

export const playable = (files: LocalFile[]) => files.filter((f) => !f.error);

const byName = (a: string, b: string) => a.localeCompare(b);

/** Disc and track order, then the file's name. */
export const inAlbumOrder = (files: LocalFile[]) =>
  [...files].sort(
    (a, b) =>
      (a.info.discNo ?? 1) - (b.info.discNo ?? 1) ||
      (a.info.trackNo ?? 9999) - (b.info.trackNo ?? 9999) ||
      byName(a.path, b.path),
  );

function groups(files: LocalFile[], keys: (file: LocalFile) => string[]) {
  const found = new Map<string, LocalFile[]>();
  for (const file of files) for (const key of keys(file)) found.set(key, [...(found.get(key) ?? []), file]);
  return found;
}

export function localAlbums(files: LocalFile[]): AlbumSummary[] {
  const all = groups(playable(files), (f) => (f.track.album?.browseId ? [f.track.album.browseId] : []));
  return [...all]
    .map(([browseId, [first, ...rest]]): AlbumSummary => {
      const artists = new Set([first, ...rest].flatMap((f) => f.track.artists));
      return {
        browseId,
        title: first.track.album!.title,
        artists: first.info.albumArtist ? [first.info.albumArtist] : [...artists].slice(0, 3),
        year: first.info.year ? String(first.info.year) : undefined,
        thumbnailUrl: [first, ...rest].find((f) => f.track.thumbnailUrl)?.track.thumbnailUrl,
        kind: "album",
      };
    })
    .sort((a, b) => byName(a.title, b.title));
}

export const localArtists = (files: LocalFile[]) =>
  [...groups(playable(files), (f) => f.track.artists)].sort(([a], [b]) => byName(a, b));

/** By folder on the disk, as `Music\Album`. */
export function localDirs(files: LocalFile[]) {
  const name = (path: string) => path.split(/[\\/]/).filter(Boolean).pop() ?? path;
  return [
    ...groups(playable(files), (f) => [[name(f.folder), ...f.dir.split(/[\\/]/)].filter(Boolean).join(" / ")]),
  ].sort(([a], [b]) => byName(a, b));
}
