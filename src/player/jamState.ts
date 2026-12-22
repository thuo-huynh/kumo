/** Where this computer stands in a Jam. Kept apart so the Player can read it. */
import { create } from "zustand";
import type { JamPermission } from "../lib/api";

export const OUT = {
  role: null as "host" | "guest" | null,
  invite: null as { code: string; link: string } | null,
  connected: false,
  guests: [] as string[],
  permission: "add" as JamPermission,
  /** The host's name, once a guest has heard from it. */
  host: null as string | null,
};

export const useJam = create(() => ({ ...OUT }));
