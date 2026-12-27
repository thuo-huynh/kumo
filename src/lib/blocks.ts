/** What the user does not want played to them: blocked, snoozed or explicit Tracks. */
import { create } from "zustand";
import { useSettings } from "../stores/settings";
import { api, type Block, type ShelfItem, type Track } from "./api";

export const useBlocks = create(() => ({ blocks: [] as Block[] }));

export async function loadBlocks() {
  useBlocks.setState({ blocks: (await api.blocks().catch(() => [])) ?? [] });
}

export async function addBlock(kind: Block["kind"], id: string, name: string, days?: number) {
  await api.block(kind, id, name, days);
  await loadBlocks();
}

export async function removeBlock({ kind, id }: Block) {
  await api.unblock(kind, id);
  await loadBlocks();
}

/** An Artist without a channel id is matched by name. */
export const artistKey = (track: Track) => track.artistId ?? track.artists[0];

/** Automatic playback passes over these; playing one by hand still works. */
export function isSkipped(track: Track, now = Date.now()): boolean {
  if (track.explicit && useSettings.getState().skipExplicit) return true;
  return useBlocks.getState().blocks.some(
    (b) =>
      (b.until == null || b.until > now) &&
      (b.kind === "track" ? b.id === track.videoId : b.id === track.artistId || track.artists.includes(b.id)),
  );
}

/**
 * Whether a suggestion is one the user does not want. Albums, and everything of Spotify, name their
 * Artists without YouTube's ids, so a blocked Artist goes by name here too.
 */
export function isUnwanted(item: ShelfItem, now = Date.now()): boolean {
  if (item.type === "track" && isSkipped(item, now)) return true;
  if (item.type === "playlist" || item.type === "library") return false;
  const names = item.type === "artist" ? [item.name] : item.artists;
  return useBlocks
    .getState()
    .blocks.some(
      (b) =>
        b.kind === "artist" &&
        (b.until == null || b.until > now) &&
        (names.includes(b.name) || names.includes(b.id) || (item.type === "artist" && item.channelId === b.id)),
    );
}
