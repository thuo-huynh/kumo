/** The Themes Kumo comes with (ADR-0029). Colours only: corners, glow, font and Accent source are settings. */
import type { Theme } from "./theme";

type Row = [id: string, background: string, surface: string, text: string, muted: string, accent: string, onAccent: string, glow1: string, glow2: string];

const DARK: Row[] = [
  ["volt", "#0C0B0A", "#1A1815", "#F3EDE4", "#A69E93", "#DDFF47", "#0F0D0B", "#A9CC1E", "#3E6B2A"],
  ["night", "#080A0E", "#141922", "#EAF2FA", "#97A6B8", "#7CD4FF", "#06121B", "#2E8FD0", "#3D48B8"],
  ["amoled", "#000000", "#121212", "#F4F4F4", "#A8A8A8", "#FFFFFF", "#000000", "#5A5A5A", "#2E2E2E"],
  ["dusk", "#0E0908", "#1F1613", "#F7EBE3", "#B3A097", "#FF9466", "#210B02", "#D9552B", "#8A2A55"],
  ["aurora", "#070C0B", "#121C1A", "#E6F5F0", "#93ABA4", "#5CF2B8", "#02170F", "#17A47B", "#2B5FB3"],
  ["wisteria", "#0B090F", "#1A1622", "#F0EAF8", "#A79DB8", "#C6A2FF", "#150829", "#7A45D6", "#B03A8C"],
  ["sepia", "#15110D", "#241E17", "#EEE2CC", "#BBAA8E", "#E3A857", "#1C1206", "#A8702A", "#6B3A22"],
  ["graphite", "#1B1D20", "#2A2D31", "#FFFFFF", "#C3C8CF", "#FFD166", "#1B1505", "#6E7F96", "#8A7340"],
  ["nord", "#2E3440", "#353C4A", "#ECEFF4", "#B4BCCB", "#88C0D0", "#10191C", "#5E9DB0", "#4C6A92"],
];
const LIGHT: Row[] = [
  ["paper", "#F6F1E9", "#FFFFFF", "#1C1813", "#665D51", "#4F6300", "#FFFFFF", "#CDE25A", "#F2C08A"],
  ["pastel", "#F5F1FA", "#FFFFFF", "#241F33", "#595270", "#6A4BC4", "#FFFFFF", "#BFA6F5", "#F3B4D2"],
  ["snow", "#ECEFF4", "#FFFFFF", "#232831", "#4C566A", "#2F5F9E", "#FFFFFF", "#9CC4EE", "#B9C9F2"],
];

const of = (base: Theme["base"]) => ([id, background, surface, text, muted, accent, onAccent, glow1, glow2]: Row) =>
  [id, { base, keys: { background, surface, text, muted, accent, onAccent, glow1, glow2 } }] as const;

/** By id; the names are in the translations. */
export const PRESETS: Record<string, Pick<Theme, "base" | "keys">> = Object.fromEntries([
  ...DARK.map(of("dark")),
  ...LIGHT.map(of("light")),
]);

export const DEFAULT_THEME = { dark: "volt", light: "paper" } as const;
