/** Podcasts and audiobooks: Shows with episodes or chapters, and how far each was heard. */
import { listen } from "@tauri-apps/api/event";
import { useQuery, useQueryClient } from "@tanstack/react-query";
import { useEffect } from "react";
import { create } from "zustand";
import { call, type Track } from "./api";
import { originOf } from "./origin";

export type ShowKind = "podcast" | "book";
export type BookOrder = "popular" | "recent";

export interface FoundShow {
  kind: ShowKind;
  source: string;
  title: string;
  author: string;
  coverUrl: string | null;
}

export interface Show extends FoundShow {
  id: string;
  saved: boolean;
}

export interface Part {
  track: Track;
  publishedAt: number | null;
}

/** Text of show notes, made safe by Rust: only words and links. */
export interface NotePiece {
  text: string;
  href?: string;
}

export interface ShowPage {
  show: Show;
  about: NotePiece[][];
  parts: Part[];
}

export interface Shelf {
  shows: Show[];
  unfinished: Part[];
  latest: Part[];
}

export interface Transcript {
  transcript: { startSec: number; speaker: string | null; text: string }[];
  /** The YouTube video whose captions these are, when the feed has no transcript. */
  captionsOf?: string | null;
}

export interface PartDetails extends Part, Transcript {
  notes: NotePiece[][];
  people: string[];
  chapters: { startSec: number; title: string }[];
}

export interface Heard {
  positionSec: number;
  played: boolean;
}

export const showsApi = {
  searchPodcasts: (query: string) => call<FoundShow[]>("spoken_search", { query }),
  searchBooks: (query: string, genre: number, language: number, page: number) =>
    call<FoundShow[]>("spoken_books", { query, genre, language, page }),
  /** Apple's chart. Not found where Apple has none. */
  chart: (country: string) => call<FoundShow[]>("spoken_chart", { country }).then((found) => found ?? []),
  /** Books of LibriVox in one language by how often they were taken, or the newest; pages start at 1. */
  bookList: (order: BookOrder, language: number, page: number) =>
    call<FoundShow[]>("spoken_book_list", { order, language, page }).then((found) => found ?? []),
  /** Reads a feed or a book; gives the id of its page. */
  open: (kind: ShowKind, source: string) => call<string>("spoken_open", { kind, source }),
  show: (id: string, refresh = false) => call<ShowPage>("spoken_show", { id, refresh }),
  save: (id: string, saved: boolean) => call<void>("spoken_save", { id, saved }),
  shelf: (kind: ShowKind) => call<Shelf>("spoken_shelf", { kind }),
  heard: () => call<Record<string, Heard> | undefined>("spoken_heard"),
  setHeard: (id: string, heard: Heard) => call<void>("spoken_set_heard", { id, ...heard }),
  details: (id: string) => call<PartDetails>("spoken_details", { id }),
  /** Looks for them on YouTube when the feed has none, which takes a few seconds. */
  captions: (id: string) => call<Transcript>("spoken_captions", { id }),
  openLink: (url: string) => call<void>("open_link", { url }),
};

export const isSpoken = (id: string) => ["podcast", "audiobook"].includes(originOf(id));

export const useHeard = create(() => ({}) as Record<string, Heard>);

export async function loadHeard() {
  useHeard.setState((await showsApi.heard().catch(() => null)) ?? {}, true);
}

export function setHeard(id: string, heard: Heard) {
  useHeard.setState({ [id]: heard });
  return showsApi.setHeard(id, heard).catch(() => {});
}

/** The last seconds are goodbyes: from there it starts over. */
const TAIL_SEC = 10;

export function resumeAt(track: Track) {
  if (!isSpoken(track.videoId)) return 0;
  const heard = useHeard.getState()[track.videoId];
  if (!heard || heard.played) return 0;
  return track.durationSec && heard.positionSec > track.durationSec - TAIL_SEC ? 0 : heard.positionSec;
}

/** Where to go on in a book: the chapter begun last, else the first not heard. */
export function nextPart(parts: Part[], heard: Record<string, Heard>) {
  const begun = parts.findLastIndex((p) => (heard[p.track.videoId]?.positionSec ?? 0) > 0);
  if (begun >= 0 && !heard[parts[begun].track.videoId].played) return begun;
  const last = parts.findLastIndex((p) => heard[p.track.videoId]?.played);
  return last + 1 < parts.length ? last + 1 : 0;
}

export function useShelf(kind: ShowKind) {
  const client = useQueryClient();
  useEffect(() => {
    const stop = listen("shows", () => void client.invalidateQueries({ queryKey: ["shows"] }));
    return () => void stop.then((off) => off());
  }, [client]);
  return useQuery({ queryKey: ["shows", "shelf", kind], queryFn: () => showsApi.shelf(kind) });
}
