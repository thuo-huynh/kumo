/** What Home has to show, in the user's order. */
import { useTranslation } from "react-i18next";
import { useQueries } from "@tanstack/react-query";
import { useEffect, useMemo } from "react";
import { api, type AlbumSummary, type CatalogItem, type HomeShelf, type Playlist, type ShelfItem, type Track } from "./api";
import { dataApi, type SmartList } from "./data";
import { isUnwanted, useBlocks } from "./blocks";
import { arrange, chartKey, isHidden, libraryKey, type HomeLayout, promote, SECTIONS, shelfKey, UPCOMING, useHomeLayout } from "./home";
import { accountCountry, chartCountries, countryNames, useCountry } from "./country";
import { useHomeSource } from "./homeSource";
import { isMusic, isSpotify, isYoutube } from "./origin";
import { catalogKeys, useCatalog, useFollowedArtists, usePlaylists, useSavedAlbums } from "./queries";
import { useShelf, type Part } from "./shows";
import { updateSettings, useSettings } from "../stores/settings";
import { useHistoryQuery, useStats } from "./useHistory";
import { useSmartLists } from "./useSmartLists";

/** More are in the Library. */
const MOST = 30;
const CONTINUE = 4;
const RECENT = 16;

/** What the Library holds: playlists, Saved albums and Followed artists. */
function useOwnShelves(): HomeShelf[] {
  const { t } = useTranslation();
  const playlists = (usePlaylists().data ?? []).filter((p) => p.trackCount > 0);
  const albums = useSavedAlbums().data ?? [];
  const artists = useFollowedArtists().data ?? [];
  const shelves: HomeShelf[] = [
    { id: libraryKey("playlists"), title: t("home.playlists"), items: playlists.map((p) => ({ type: "library", ...p })) },
    { id: libraryKey("albums"), title: t("home.albums"), items: albums.map((a) => ({ type: "album", ...a })) },
    { id: libraryKey("artists"), title: t("home.artists"), items: artists.map((a) => ({ type: "artist", ...a })) },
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

export type Place = Extract<ShelfItem, { type: "album" | "artist" }>;

/** The Albums, or without one the Artists, of the latest listens. */
export function placesOf(tracks: Track[]): Place[] {
  const places = new Map<string, Place>();
  for (const { videoId, album, artists, artistId, thumbnailUrl } of tracks) {
    // Spotify's own names stand only until the song is found; a podcast and a Station are not music.
    if (!isMusic(videoId) || isSpotify(videoId)) continue;
    const id = album?.browseId || artistId;
    if (!id || places.has(id)) continue;
    places.set(
      id,
      album?.browseId
        ? { type: "album", browseId: id, title: album.title, artists, thumbnailUrl, kind: "album" }
        : { type: "artist", channelId: id, name: artists[0], thumbnailUrl },
    );
  }
  return [...places.values()];
}

/** What was being heard and not finished. */
function useUnfinished(): Part[] {
  const [podcasts, books] = [useShelf("podcast").data?.unfinished ?? [], useShelf("book").data?.unfinished ?? []];
  // One of each comes first, so a book is not lost behind many episodes.
  return [...podcasts.slice(0, 1), ...books.slice(0, 1), ...podcasts.slice(1), ...books.slice(1)].slice(0, CONTINUE);
}

/** Artists like the one heard most. `on` is whether anything may be asked for. */
function useSimilar(on: boolean, unwanted: (item: ShelfItem) => boolean) {
  const heard = useStats(null, null).data?.artists ?? [];
  const seed = heard.find((a) => a.id && isYoutube(a.id) && !unwanted({ type: "artist", channelId: a.id, name: a.name }));
  const id = seed?.id ?? "";
  const { data } = useCatalog(catalogKeys.similar(id), () => api.similar(id), on && id !== "");
  const items = (data ?? []).map((a) => ({ type: "artist" as const, ...a })).filter((a) => !unwanted(a));
  return { name: seed?.name, items };
}

export type Section =
  | { key: string; name: string; kind: "daylist"; list: SmartList }
  | { key: string; name: string; kind: "shortcuts"; items: Shortcut[] }
  | { key: string; name: string; kind: "quick"; tracks: Track[] }
  | { key: string; name: string; kind: "continue"; items: Part[] }
  | { key: string; name: string; kind: "lists"; lists: SmartList[] }
  | { key: string; name: string; kind: "upcoming" }
  | { key: string; name: string; kind: "shelf"; items: HomeShelf["items"]; more?: string };

/** The shelves of the source in use, without what the user does not want. */
function useSuggestions(unwanted: (item: ShelfItem) => boolean) {
  const { i18n } = useTranslation();
  const source = useHomeSource();
  const language = i18n.language === "vi" ? "vi" : "en";
  const spotify = source === "spotify";
  const country = useCountry();
  const catalog = useCatalog(
    spotify ? catalogKeys.spotifyHome(language) : catalogKeys.home(language, country ?? ""),
    () => (spotify ? api.spotifyHome(language, Intl.DateTimeFormat().resolvedOptions().timeZone) : api.home(language, country!)),
    source !== undefined && (spotify || country !== undefined),
  );
  // Its charts are not there at every hour, so what they told is remembered.
  const told = useMemo(() => (spotify && country ? accountCountry(catalog.data ?? [], country) : undefined), [spotify, country, catalog.data]);
  const known = useSettings((s) => s.spotifyCountry);
  useEffect(() => {
    if (told && told !== known) void updateSettings({ spotifyCountry: told });
  }, [told, known]);
  const account = told ?? known;
  const elsewhere = spotify && !!account && !!country && account !== country;
  const shelves = (catalog.data ?? [])
    .filter((shelf) => !(elsewhere && shelf.regional))
    .map((shelf) => ({ ...shelf, items: shelf.items.filter((item) => !unwanted(item)) }))
    .filter((shelf) => shelf.items.length);
  return { source, catalog, shelves };
}

/** What the country listens to, and those music in English comes from. YouTube Music's own page has the first already. */
function useCharts(source: string | undefined, layout: HomeLayout, unwanted: (item: ShelfItem) => boolean): Section[] {
  const { t, i18n } = useTranslation();
  const language = i18n.language === "vi" ? "vi" : "en";
  const country = useCountry();
  const countries = country && source ? chartCountries(country).filter((code) => source === "spotify" || code !== country) : [];
  const answers = useQueries({
    queries: countries.map((code) => ({
      queryKey: ["catalog", catalogKeys.country(language, code)],
      // The copy on disk is for when the network is not there.
      queryFn: () =>
        api.countryCharts(language, code).catch(async (error) => {
          const kept = await api.catalogCached<CatalogItem[]>(catalogKeys.country(language, code)).catch(() => null);
          if (kept) return kept;
          throw error;
        }),
      staleTime: 60 * 60 * 1000,
      retry: 1,
      enabled: !isHidden(chartKey(code), layout),
    })),
  });
  const name = countryNames(language);
  return countries.flatMap((code, i): Section[] => {
    const key = chartKey(code);
    const items = (answers[i].data ?? []).filter((item) => !unwanted(item));
    // One that is off is still listed where Home is arranged.
    return items.length || isHidden(key, layout) ? [{ key, name: t("homePage.chart", { country: name(code) }), kind: "shelf", items }] : [];
  });
}

export function useHome() {
  const { t } = useTranslation();
  const layout = useHomeLayout();
  const blocks = useBlocks((s) => s.blocks);
  const explicit = useSettings((s) => s.skipExplicit);
  // eslint-disable-next-line react-hooks/exhaustive-deps -- it reads these two by itself
  const unwanted = useMemo(() => (item: ShelfItem) => isUnwanted(item), [blocks, explicit]);
  const { source, catalog, shelves } = useSuggestions(unwanted);
  const charts = useCharts(source, layout, unwanted);
  const own = useOwnShelves();
  const shortcuts = shortcutsOf(usePlaylists().data ?? [], useSavedAlbums().data ?? []);
  const lists = useSmartLists().data?.lists ?? [];
  const unfinished = useUnfinished();
  const heard = useHistoryQuery(["latest"], () => dataApi.historyPage({ before: null, query: "", source: null })).data ?? [];
  const recent = placesOf(heard.map((h) => h.track)).filter((place) => !unwanted(place)).slice(0, RECENT);
  const following = useFollowedArtists().data ?? [];

  const [shortcutsKey, dayKey, quickKey, albumsKey, goingKey, recentKey, forYouKey, similarKey, pinnedKey] = SECTIONS;
  const ofYoutube = source === "youtube";
  const similarOff = isHidden(similarKey, layout);
  const similar = useSimilar(ofYoutube && !similarOff, unwanted);
  // Spotify chose its order for this user, so nothing of it is brought forward.
  const quick = ofYoutube ? promote(shelves, "track", layout) : undefined;
  const albums = ofYoutube ? promote(shelves, "album", layout) : undefined;
  const daylist = lists.find((l) => l.id === "daylist");
  const forYou = lists.filter((l) => l !== daylist && l.tracks.length > 0);
  const sections: Section[] = [];
  if (daylist) sections.push({ key: dayKey, name: t("homePage.daylist"), kind: "daylist", list: daylist });
  if (shortcuts.length) sections.push({ key: shortcutsKey, name: t("homePage.shortcuts"), kind: "shortcuts", items: shortcuts });
  if (quick) sections.push({ key: quickKey, name: t("homePage.quick"), kind: "quick", tracks: quick.items.filter((i) => i.type === "track") });
  if (albums) sections.push({ key: albumsKey, name: t("homePage.albums"), kind: "shelf", items: albums.items });
  if (unfinished.length) sections.push({ key: goingKey, name: t("homePage.continue"), kind: "continue", items: unfinished });
  if (recent.length) sections.push({ key: recentKey, name: t("homePage.recent"), kind: "shelf", items: recent, more: "/history" });
  if (forYou.length) sections.push({ key: forYouKey, name: t("smartLists.title"), kind: "lists", lists: forYou });
  // While it is off nothing is known of it but whose Artists they would be like.
  if (ofYoutube && similar.name && (similarOff || similar.items.length))
    sections.push({ key: similarKey, name: t("homePage.similar", { name: similar.name }), kind: "shelf", items: similar.items });
  if (layout.pins.length) sections.push({ key: pinnedKey, name: t("home.pinned"), kind: "shelf", items: layout.pins });
  if (following.length) sections.push({ key: UPCOMING, name: t("upcoming.title"), kind: "upcoming" });
  for (const shelf of [...own, ...shelves])
    if (shelf !== quick && shelf !== albums) sections.push({ key: shelfKey(shelf), name: shelf.title, kind: "shelf", items: shelf.items });

  sections.push(...charts);

  // Two shelves of the Catalog can have the same title; they stay together.
  const order = arrange([...new Set(sections.map((s) => s.key))], layout.order);
  return { sections: order.flatMap((key) => sections.filter((s) => s.key === key)), layout, catalog, source };
}
