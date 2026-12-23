/** Songs of a Spotify library in the Queues: their copies in the Catalog, once found. */
import { listen } from "@tauri-apps/api/event";
import { api } from "../lib/api";
import { isSpotify } from "../lib/origin";
import { usePlayer } from "./store";

async function replaceFound() {
  const { queue, queues, replaceTracks } = usePlayer.getState();
  const ids = [queue, ...queues.map((slot) => slot.queue)].flatMap((q) => q.items.map((t) => t.videoId));
  const waiting = [...new Set(ids.filter(isSpotify))];
  if (waiting.length) replaceTracks((await api.spotifyFound(waiting)) ?? {});
}

export function connectSpotify() {
  void listen("library", () => void replaceFound().catch(() => {}));
}
