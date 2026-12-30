import { listen } from "@tauri-apps/api/event";
import { useMutation, useQuery, useQueryClient, type QueryClient } from "@tanstack/react-query";
import { useTranslation } from "react-i18next";
import { api, toApiError, type AlbumSummary, type ArtistSummary, type CatalogItem, type Track } from "./api";
import { toast } from "../stores/ui";
import { isYoutube } from "./origin";

const STALE = 5 * 60 * 1000;

/**
 * A Catalog page: the copy saved on disk shows at once, the network refreshes it.
 * `stale` is true when the refresh failed and only the saved copy is on screen.
 */
export function useCatalog<T>(key: string, fetch: () => Promise<T>, enabled = true) {
  const live = useQuery({ queryKey: ["catalog", key], queryFn: fetch, staleTime: STALE, retry: 1, enabled });
  const saved = useQuery({
    queryKey: ["cached", key],
    queryFn: () => api.catalogCached<T>(key).catch(() => null),
    enabled: enabled && live.data === undefined,
    staleTime: Infinity,
    gcTime: 0,
  });
  const data = live.data ?? saved.data ?? undefined;
  return {
    data,
    loading: data === undefined && !live.isError,
    error: data === undefined && live.error ? toApiError(live.error) : null,
    stale: data !== undefined && live.isError,
    /** Why the network did not refresh it, also while the saved copy shows. */
    failed: live.error ? toApiError(live.error).code : null,
    retry: () => void live.refetch(),
  };
}

export const catalogKeys = {
  home: (language: string, country: string) => `home:${language}:${country}`,
  country: (language: string, country: string) => `country:${language}:${country}`,
  spotifyHome: (language: string) => `home:spotify:${language}`,
  similar: (id: string) => `similar:${id}`,
  album: (id: string) => `album:${id}`,
  artist: (id: string) => `artist:${id}`,
  playlist: (id: string) => `playlist:${id}`,
};

export function prefetchItem(client: QueryClient, item: CatalogItem) {
  const query = (key: string, queryFn: () => Promise<unknown>) =>
    void client.prefetchQuery({ queryKey: ["catalog", key], queryFn, staleTime: STALE });
  if (item.type === "album" && isYoutube(item.browseId))
    query(catalogKeys.album(item.browseId), () => api.album(item.browseId));
  if (item.type === "artist" && isYoutube(item.channelId))
    query(catalogKeys.artist(item.channelId), () => api.artist(item.channelId));
  if (item.type === "playlist" && isYoutube(item.playlistId))
    query(catalogKeys.playlist(item.playlistId), () => api.catalogPlaylist(item.playlistId));
}

export const useLiked = () => useQuery({ queryKey: ["library", "liked"], queryFn: api.likedList });
export const usePlaylists = () => useQuery({ queryKey: ["library", "playlists"], queryFn: api.playlists });
export const usePlaylist = (id: string) =>
  useQuery({ queryKey: ["library", "playlist", id], queryFn: () => api.playlist(id), retry: false });
export const useSavedAlbums = () => useQuery({ queryKey: ["library", "albums"], queryFn: api.savedAlbums });
export const useFollowedArtists = () => useQuery({ queryKey: ["library", "artists"], queryFn: api.followedArtists });

/** Every Library write refreshes all Library views and reports failures. */
export function useLibraryMutation<A, R>(write: (args: A) => Promise<R>, done?: (result: R, args: A) => void) {
  const client = useQueryClient();
  const { t } = useTranslation();
  return useMutation({
    mutationFn: write,
    onSuccess: (result, args) => {
      void client.invalidateQueries({ queryKey: ["library"] });
      done?.(result, args);
    },
    onError: (error) => toast(t(`error.${toApiError(error).code}`), "error"),
  });
}

export const useToggleLiked = () => useLibraryMutation((track: Track) => api.toggleLiked(track));
export const useToggleSavedAlbum = () => useLibraryMutation((album: AlbumSummary) => api.toggleSavedAlbum(album));
export const useToggleFollowed = () => useLibraryMutation((artist: ArtistSummary) => api.toggleFollowedArtist(artist));

/** Shows what Kumo adds to the Library by itself. */
export function followLibrary(client: QueryClient) {
  void listen("library", () => void client.invalidateQueries({ queryKey: ["library"] }));
}
