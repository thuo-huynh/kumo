import { useQueryClient, type QueryClient } from "@tanstack/react-query";
import i18n from "./i18n";
import { usePlayer } from "../player/store";
import { toast } from "../stores/ui";
import { api, type ShelfItem, type SpotifyPlaylistPage, type Track } from "./api";
import { isSpotify, isYoutube } from "./origin";
import { catalogKeys } from "./queries";

type Playable = Extract<ShelfItem, { type: "library" | "album" | "playlist" }>;

/** An Album of Spotify is looked for song by song, so it is opened first. */
export const canPlay = (item: ShelfItem): item is Playable =>
  item.type === "library" || item.type === "playlist" || (item.type === "album" && isYoutube(item.browseId));

/** A playlist of the Catalog, or one of Spotify by its address. */
export const openPlaylist = (id: string): Promise<SpotifyPlaylistPage> => (isSpotify(id) ? api.spotifyPlaylist(id) : api.catalogPlaylist(id));

function tracksOf(client: QueryClient, item: Playable): Promise<{ tracks: Track[] }> {
  switch (item.type) {
    case "library":
      return client.fetchQuery({ queryKey: ["library", "playlist", item.id], queryFn: () => api.playlist(item.id) });
    case "album":
      return client.fetchQuery({ queryKey: ["catalog", catalogKeys.album(item.browseId)], queryFn: () => api.album(item.browseId) });
    case "playlist":
      return client.fetchQuery({ queryKey: ["catalog", catalogKeys.playlist(item.playlistId)], queryFn: () => openPlaylist(item.playlistId) });
  }
}

/** What a preview of a card plays: the first Track of a list, the top song or video of an Artist. */
export async function firstTrack(client: QueryClient, item: ShelfItem): Promise<Track | undefined> {
  if (item.type === "track") return item;
  if (item.type !== "artist") return canPlay(item) ? (await tracksOf(client, item)).tracks[0] : undefined;
  if (!isYoutube(item.channelId)) return undefined;
  const { topSongs, videos } = await client.fetchQuery({ queryKey: ["catalog", catalogKeys.artist(item.channelId)], queryFn: () => api.artist(item.channelId) });
  return topSongs[0] ?? videos?.[0];
}

/** Plays an Album or a playlist without opening it. */
export function usePlayItem() {
  const client = useQueryClient();
  return async (item: Playable, title: string) => {
    try {
      const { tracks } = await tracksOf(client, item);
      if (tracks.length) usePlayer.getState().playQueue(tracks, 0);
    } catch {
      toast(i18n.t("homePage.unplayable", { name: title }));
    }
  };
}
