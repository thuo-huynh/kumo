/** The IPC for radio and suggestions; the rest of the door is in `api.ts`. */
import { call, type Track } from "./api";

/** What a radio starts from. A category is a genre or a mood. */
export type Seed =
  | { kind: "track"; videoId: string }
  | { kind: "artist"; channelId: string }
  | { kind: "album"; browseId: string }
  | { kind: "category"; params: string };

export interface Category {
  /** The Catalog's heading, such as genres or moods. */
  group: string;
  title: string;
  params: string;
}

export const MAX_SEEDS = 5;

export const radioApi = {
  radio: (seed: Seed, exclude: string[] = []) =>
    call<Track[]>("radio_for", { seed, exclude }).then((t) => t ?? []),
  build: (seeds: Seed[], percentNew: number) =>
    call<Track[]>("radio_build", { seeds, percentNew }).then((t) => t ?? []),
  suggestions: (tracks: Track[], count: number) =>
    call<Track[]>("radio_enhance", { tracks, count }).then((t) => t ?? []),
  categories: () => call<Category[]>("radio_categories").then((c) => c ?? []),
  resetTaste: () => call<void>("taste_reset"),
};
