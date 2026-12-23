/** What Home has to show, in the user's order. */
import { useTranslation } from "react-i18next";
import { api, type AlbumSummary, type HomeShelf, type Playlist, type ShelfItem, type Track } from "./api";
import { dataApi, type SmartList } from "./data";
import { arrange, promote, SECTIONS, UPCOMING, useHomeLayout } from "./home";
import { originOf } from "./origin";
import { catalogKeys, useCatalog, useFollowedArtists, usePlaylists, useSavedAlbums } from "./queries";
import { useShelf, type Part } from "./shows";
import { useHistoryQuery } from "./useHistory";
import { useSmartLists } from "./useSmartLists";

/** More are in the Library. */
const MOST = 30;
const CONTINUE = 4;

/** What the Library holds: playlists, Saved albums and Followed artists. */
function useOwnShelves(): HomeShelf[] {
  const { t } = useTranslation();
  const playlists = (usePlaylists().data ?? []).filter((p) => p.trackCount > 0);
  const albums = useSavedAlbums().data ?? [];
  const artists = useFollowedArtists().data ?? [];
  const shelves: HomeShelf[] = [
    { title: t("home.playlists"), items: playlists.map((p) => ({ type: "library", ...p })) },
    { title: t("home.albums"), items: albums.map((a) => ({ type: "album", ...a })) },
    { title: t("home.artists"), items: artists.map((a) => ({ type: "artist", ...a })) },
  ];
  return shelves.filter((s) => s.items.length).map((s) => ({ ...s, items: s.items.slice(0, MOST) }));
}

const SHORTCUTS = 8;
export type Shortcut = Extract<ShelfItem, { type: "library" | "album" }>;

/** The liked Tracks, then playlists, with room for the latest Saved albums. */
export function shortcutsOf(playlists: Playlist[], albums: AlbumSummary[]): Shortcut[] {
  const lists = playlists
    .filter((p) => p.trackCount > 0)
    .sort((a, b) => Number(b.isLiked) - Number(a.isLiked))
    .map((p) => ({ type: "library" as const, ...p }));
  const saved = albums.map((a) => ({ type: "album" as const, ...a }));
  const room = Math.max(SHORTCUTS / 2, SHORTCUTS - saved.length);
  return [...lists.slice(0, room), ...saved].slice(0, SHORTCUTS);
}

export type Going = { kind: "part"; part: Part } | { kind: "place"; title: string; sub: string; cover?: string; to: string; artist?: boolean };

/** The Albums, or without one the Artists, of the latest listens. */
export function placesOf(tracks: Track[]): Going[] {
  const places = new Map<string, Going>();
  for (const track of tracks) {
    if (originOf(track.videoId) === "spotify") continue;
    const by = track.artists.join(", ");
    if (track.album?.browseId) {
      const to = `/album/${track.album.browseId}`;
      if (!places.has(to)) places.set(to, { kind: "place", title: track.album.title, sub: by, cover: track.thumbnailUrl, to });
    } else if (track.artistId) {
      const to = `/artist/${track.artistId}`;
      if (!places.has(to)) places.set(to, { kind: "place", title: track.artists[0], sub: "", cover: track.thumbnailUrl, to, artist: true });
    }
  }
  return [...places.values()];
}

function useGoing(): Going[] {
  const heard = useHistoryQuery(["latest"], () => dataApi.historyPage({ before: null, query: "", source: null })).data ?? [];
  const parts = [useShelf("podcast").data, useShelf("book").data].flatMap((shelf) => (shelf?.unfinished ?? []).slice(0, 1));
  const places = placesOf(heard.map((h) => h.track));
  return [...parts.map((part) => ({ kind: "part" as const, part })), ...places].slice(0, CONTINUE);
}

export type Section =
  | { key: string; name: string; kind: "daylist"; list: SmartList }
  | { key: string; name: string; kind: "shortcuts"; items: Shortcut[] }
  | { key: string; name: string; kind: "quick"; tracks: Track[] }
  | { key: string; name: string; kind: "continue"; items: Going[] }
  | { key: string; name: string; kind: "upcoming" }
  | { key: string; name: string; kind: "shelf"; items: HomeShelf["items"] };

export function useHome() {
  const { t } = useTranslation();
  const layout = useHomeLayout();
  const catalog = useCatalog(catalogKeys.home, api.home);
  const own = useOwnShelves();
  const shortcuts = shortcutsOf(usePlaylists().data ?? [], useSavedAlbums().data ?? []);
  const lists = useSmartLists().data?.lists ?? [];
  const going = useGoing();
  const following = useFollowedArtists().data ?? [];

  const shelves = catalog.data ?? [];
  const quick = promote(shelves, "track", layout);
  const albums = promote(shelves, "album", layout);
  const daylist = lists.find((l) => l.id === "daylist");
  const [shortcutsKey, dayKey, quickKey, albumsKey, goingKey, pinnedKey] = SECTIONS;
  const sections: Section[] = [];
  if (daylist) sections.push({ key: dayKey, name: t("homePage.daylist"), kind: "daylist", list: daylist });
  if (shortcuts.length) sections.push({ key: shortcutsKey, name: t("homePage.shortcuts"), kind: "shortcuts", items: shortcuts });
  if (quick) sections.push({ key: quickKey, name: t("homePage.quick"), kind: "quick", tracks: quick.items.filter((i) => i.type === "track") });
  if (albums) sections.push({ key: albumsKey, name: t("homePage.albums"), kind: "shelf", items: albums.items });
  if (going.length) sections.push({ key: goingKey, name: t("homePage.continue"), kind: "continue", items: going });
  if (layout.pins.length) sections.push({ key: pinnedKey, name: t("home.pinned"), kind: "shelf", items: layout.pins });
  if (following.length) sections.push({ key: UPCOMING, name: t("upcoming.title"), kind: "upcoming" });
  for (const shelf of [...own, ...shelves])
    if (shelf !== quick && shelf !== albums) sections.push({ key: shelf.title, name: shelf.title, kind: "shelf", items: shelf.items });

  // Two shelves of the Catalog can have the same title; they stay together.
  const order = arrange([...new Set(sections.map((s) => s.key))], layout.order);
  return { sections: order.flatMap((key) => sections.filter((s) => s.key === key)), layout, catalog };
}
