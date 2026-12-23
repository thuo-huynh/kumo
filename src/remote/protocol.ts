import type { Corners, Glow, Keys, Theme } from "../lib/theme";

/** What passes between Kumo and a paired phone; mirrors `src-tauri/src/remote`. */
export type PlayerCommand =
  | { type: "play" | "pause" | "toggle" | "next" | "previous" }
  | { type: "seek"; position: number }
  | { type: "volume"; volume: number }
  | { type: "jump"; position: number };

export interface Snapshot {
  track: { title: string; artists: string[]; thumbnailUrl?: string | null } | null;
  status: string;
  positionSec: number;
  durationSec: number;
  volume: number;
  muted: boolean;
  upNext: { position: number; title: string; artists: string[] }[];
  language: string;
  /** What the computer wears; the page turns it into colours itself. */
  theme?: { base: Theme["base"]; keys: Keys; glow: Glow; corners: Corners; accent: string } | null;
}

export type ToPhone =
  | { type: "state"; state: Snapshot }
  | { type: "output"; here: boolean; elsewhere: boolean }
  | { type: "load"; loadId: number; url: string }
  | { type: "play" }
  | { type: "pause" }
  | { type: "seek"; position: number }
  | { type: "volume"; volume: number; muted: boolean }
  | { type: "speed"; speed: number };
