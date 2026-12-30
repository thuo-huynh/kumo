import { useMemo } from "react";
import type { CatalogItem, HomeShelf } from "./api";
import i18n from "./i18n";
import { updateSettings, useSettings } from "../stores/settings";

export interface HomeLayout {
  /** Shelves by key (`shelfKey`), Kumo's own sections by theirs. */
  hidden: string[];
  /** In the order wanted. What is not listed keeps its usual place. */
  order: string[];
  pins: CatalogItem[];
  /** Sections that start off, and were turned on. */
  shown?: string[];
}

export const EMPTY_HOME: HomeLayout = { hidden: [], order: [], pins: [] };

/** Kumo's own sections, in the order they start in. The other shelves come after them. */
export const SECTIONS = ["shortcuts", "daylist", "quick", "albums", "continue", "recent", "forYou", "similar", "pinned", "upcoming"].map(
  (name) => `kumo:${name}`,
);
/** Off until asked for: it sends the names of Followed artists out. */
export const UPCOMING = "kumo:upcoming";
const OFF_AT_FIRST = [UPCOMING];

/** The shelves of the Library, by the names their titles have in `i18n`. */
export const LIBRARY_SHELVES = ["playlists", "albums", "artists"] as const;
export const libraryKey = (name: (typeof LIBRARY_SHELVES)[number]) => `library:${name}`;

/** What a country listens to, whatever the language and the source. */
export const chartKey = (country: string) => `chart:${country}`;

/** Spotify's shelves go by their address, since a title can change with the hour; those of YouTube Music have only a title. */
export const shelfKey = (shelf: HomeShelf) => shelf.id ?? shelf.title;

/** Orders saved before went by the title of a Library shelf, in the language of then. */
function renamed(layout: HomeLayout | null): HomeLayout {
  if (!layout) return EMPTY_HOME;
  const names = new Map(
    LIBRARY_SHELVES.flatMap((name) => ["vi", "en"].map((lng) => [String(i18n.getResource(lng, "translation", `home.${name}`)), libraryKey(name)] as const)),
  );
  const keys = (list: string[]) => list.map((key) => names.get(key) ?? key);
  return { ...layout, hidden: keys(layout.hidden), order: keys(layout.order) };
}

export function useHomeLayout() {
  const saved = useSettings((s) => s.home);
  return useMemo(() => renamed(saved), [saved]);
}

const layout = () => renamed(useSettings.getState().home);
const save = (change: Partial<HomeLayout>) => updateSettings({ home: { ...layout(), ...change } });

/** Sections new to a saved order go where they start, the rest after what was ordered. */
export function arrange(keys: string[], order: string[]): string[] {
  const placed = [...new Set(order)].filter((key) => keys.includes(key));
  for (const key of keys) {
    if (placed.includes(key)) continue;
    const at = SECTIONS.indexOf(key);
    if (at < 0) {
      placed.push(key);
      continue;
    }
    const before = SECTIONS.slice(0, at).findLast((other) => placed.includes(other));
    placed.splice(before ? placed.indexOf(before) + 1 : 0, 0, key);
  }
  return placed;
}

/** The first shelf of a kind leads the page, unless the user has put it somewhere or away. */
export function promote(shelves: HomeShelf[], type: "track" | "album", { order, hidden }: HomeLayout): HomeShelf | undefined {
  return shelves.find((s) => s.items.length > 0 && s.items.every((i) => i.type === type) && !order.includes(shelfKey(s)) && !hidden.includes(shelfKey(s)));
}

export const isHidden = (key: string, { hidden, shown }: HomeLayout) =>
  OFF_AT_FIRST.includes(key) ? !shown?.includes(key) : hidden.includes(key);

const toggled = (list: string[], key: string) => (list.includes(key) ? list.filter((k) => k !== key) : [...list, key]);

export const toggleHidden = (key: string) =>
  save(OFF_AT_FIRST.includes(key) ? { shown: toggled(layout().shown ?? [], key) } : { hidden: toggled(layout().hidden, key) });

export const moveShelf = (keys: string[], from: number, to: number) => {
  const order = [...keys];
  order.splice(to, 0, ...order.splice(from, 1));
  // Shelves that are not there now, as without a network, keep their place too.
  const before = layout().order;
  before.forEach((key, i) => {
    if (!order.includes(key)) order.splice(i ? order.indexOf(before[i - 1]) + 1 : 0, 0, key);
  });
  return save({ order });
};

/** Pins stay: they were chosen one by one. */
export const resetHome = () => save({ hidden: [], order: [], shown: [] });

export const itemId = (item: CatalogItem) =>
  item.type === "track" ? item.videoId : item.type === "album" ? item.browseId : item.type === "artist" ? item.channelId : item.playlistId;

export const togglePin = (item: CatalogItem) => {
  const { pins } = layout();
  const id = itemId(item);
  return save({ pins: pins.some((p) => itemId(p) === id) ? pins.filter((p) => itemId(p) !== id) : [...pins, item] });
};
