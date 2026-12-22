import type { CatalogItem, HomeShelf } from "./api";
import { updateSettings, useSettings } from "../stores/settings";

export interface HomeLayout {
  hidden: string[];
  /** Shelf titles in the order wanted; shelves not listed keep the Catalog's order after them. */
  order: string[];
  pins: CatalogItem[];
}

export const EMPTY_HOME: HomeLayout = { hidden: [], order: [], pins: [] };

export const useHomeLayout = () => useSettings((s) => s.home) ?? EMPTY_HOME;

const layout = () => useSettings.getState().home ?? EMPTY_HOME;
const save = (change: Partial<HomeLayout>) => updateSettings({ home: { ...layout(), ...change } });

export function arrange(shelves: HomeShelf[], order: string[]): HomeShelf[] {
  const rank = (title: string) => (order.includes(title) ? order.indexOf(title) : order.length);
  return [...shelves].sort((a, b) => rank(a.title) - rank(b.title));
}

export const toggleHidden = (title: string) => {
  const { hidden } = layout();
  return save({ hidden: hidden.includes(title) ? hidden.filter((t) => t !== title) : [...hidden, title] });
};

export const moveShelf = (titles: string[], from: number, to: number) => {
  const order = [...titles];
  order.splice(to, 0, ...order.splice(from, 1));
  return save({ order });
};

export const itemId = (item: CatalogItem) =>
  item.type === "track" ? item.videoId : item.type === "album" ? item.browseId : item.type === "artist" ? item.channelId : item.playlistId;

export const togglePin = (item: CatalogItem) => {
  const { pins } = layout();
  const id = itemId(item);
  return save({ pins: pins.some((p) => itemId(p) === id) ? pins.filter((p) => itemId(p) !== id) : [...pins, item] });
};
