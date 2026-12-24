/** Where this computer stands in a Jam. Kept apart so the Player can read it. */
import { create } from "zustand";
import type { JamPermission, Track } from "../lib/api";

export const OUT = {
  role: null as "host" | "guest" | null,
  invite: null as { code: string; link: string } | null,
  connected: false,
  guests: [] as string[],
  permission: "add" as JamPermission,
  /** A guest's: the speed the host plays at. */
  speed: null as number | null,
  /** A guest's: the title of the host's Track, when it is one not to play here. */
  filtered: null as string | null,
  /** The host's name, once a guest has heard from it. */
  host: null as string | null,
};

export const useJam = create(() => ({ ...OUT }));

export interface Blend {
  /** Taste match, 0 to 100. */
  score: number;
  /** Host then guest in a Jam; this side then the friend from a file. */
  names: [string, string];
  tracks: Track[];
  /** Whose taste each Track is from, by the order of `names`. Empty from an older Kumo. */
  sides?: ("both" | "first" | "second")[];
  /** Artists both play. */
  shared?: string[];
}

/** Kept when the room is left, so the Blend can still be saved. */
export const useBlend = create(() => ({
  /** This side has agreed and waits for the other. */
  asked: false,
  /** Who has asked this host and waits for it. */
  offer: null as string | null,
  result: null as Blend | null,
}));
