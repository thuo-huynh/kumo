/** A Theme turned into the tokens of the stylesheet, and the settings that apply to every Theme. */
import type { Settings } from "./api";
import { blend, contrast, HEX, onColor, readable, READABLE, vibrant } from "./color";
import { DEFAULT_THEME, PRESETS } from "./themes";

/** What a Theme must have; the rest is worked out when it is missing. */
export const KEYS = ["background", "surface", "text", "accent", "glow1", "glow2"] as const;
const OPTIONAL = ["muted", "onAccent"] as const;
export type Keys = Record<(typeof KEYS)[number], string> & Partial<Record<(typeof OPTIONAL)[number], string>>;

export interface Theme {
  name: string;
  base: "dark" | "light";
  keys: Keys;
}

export interface OwnTheme extends Theme {
  id: string;
}

export type Glow = "off" | "soft" | "medium" | "strong";
/** How the glows move while something plays. */
export type GlowMotion = "clouds" | "lava" | "still";
export type Corners = "square" | "slight" | "medium" | "round";

export const FONTS = ["", "system-ui", "Segoe UI", "Arial", "Georgia", "Consolas"];
const RADIUS: Record<Corners, number> = { square: 0, slight: 2, medium: 8, round: 16 };
const GLOW: Record<Theme["base"], Record<Glow, number>> = {
  dark: { off: 0, soft: 0.16, medium: 0.33, strong: 0.5 },
  light: { off: 0, soft: 0.28, medium: 0.5, strong: 0.8 },
};
const SECOND = 0.8;

/** How much of a glow colour the background takes, 0 to 1. */
export const glowShare = (base: Theme["base"], glow: Glow) => GLOW[base][glow];

/** Where soft blobs lie over each other they are a little stronger than one alone. */
const OVERLAP = 1.08;

/** A Theme read from a file or the Settings, or null when it cannot be used. Files from before M5 have no glows. */
export function validTheme(value: unknown): Theme | null {
  const t = value as Partial<Theme> | null;
  if (!t || typeof t !== "object" || typeof t.name !== "string" || (t.base !== "dark" && t.base !== "light")) return null;
  const given = (t.keys ?? {}) as Record<string, unknown>;
  const keys: Record<string, string> = {};
  for (const key of [...KEYS, ...OPTIONAL]) {
    const color = given[key];
    if (color === undefined) continue;
    if (typeof color !== "string" || !HEX.test(color)) return null;
    keys[key] = color;
  }
  if (!keys.background || !keys.surface || !keys.text || !keys.accent) return null;
  keys.glow1 ??= keys.accent;
  keys.glow2 ??= blend(keys.accent, 0.5, keys.background);
  return { name: t.name.slice(0, 60), base: t.base, keys: keys as Keys };
}

export function ownThemes(settings: Pick<Settings, "themes">): OwnTheme[] {
  return (settings.themes ?? []).flatMap((value) => {
    const theme = validTheme(value);
    return theme && typeof value.id === "string" ? [{ ...theme, id: value.id }] : [];
  });
}

/** The Theme with this id when it is of this kind, else the default one. */
export function findTheme(settings: Pick<Settings, "themes">, id: string, base: Theme["base"]): OwnTheme {
  const own = ownThemes(settings).find((x) => x.id === id && x.base === base);
  if (own) return own;
  const known = PRESETS[id]?.base === base ? id : DEFAULT_THEME[base];
  return { id: known, name: known, ...PRESETS[known] };
}

const mix = (a: string, percent: number, b = "transparent") => `color-mix(in srgb, ${a} ${percent}%, ${b})`;

/**
 * Every colour text can lie on: the page, the surfaces, and the page behind a blob of either glow
 * or a mixture of both. The blobs travel (ADR-0029), so any text can have one right behind it.
 */
export function textBackgrounds({ base, keys }: Pick<Theme, "base" | "keys">, glow: Glow): string[] {
  const share = GLOW[base][glow] * OVERLAP;
  const mixtures = [0, 0.25, 0.5, 0.75, 1].map((second) => blend(keys.glow2, second, keys.glow1));
  return [keys.background, keys.surface, ...mixtures.map((color) => blend(color, share, keys.background))];
}

/** The Theme's text, paler or darker only where it would not read. */
export const primaryText = (theme: Pick<Theme, "base" | "keys">, glow: Glow) =>
  readable(theme.keys.text, textBackgrounds(theme, glow), theme.base === "dark" ? "#ffffff" : "#000000");

/** Secondary text that reads on all of them. */
export function secondaryText(theme: Pick<Theme, "base" | "keys">, glow: Glow): string {
  const { keys } = theme;
  return readable(keys.muted ?? blend(keys.text, 0.62, keys.background), textBackgrounds(theme, glow), primaryText(theme, glow));
}

const WASH = 0.42;

/**
 * How much of a cover's colour the background can take with text still reading on it, 0 to 0.42.
 * The wash hides the glows under it, so only the background counts. A little is kept back for the way it fades out.
 */
export function washShare(color: string, theme: Pick<Theme, "base" | "keys">, glow: Glow): number {
  const texts = [primaryText(theme, glow), secondaryText(theme, glow)];
  for (let share = WASH; share > 0; share -= 0.03) {
    if (texts.every((text) => contrast(text, blend(color, share, theme.keys.background)) >= READABLE + 0.35)) return share;
  }
  return 0;
}

/** An Accent from a cover or the user, made to read on this Theme. */
export const fitAccent = (accent: string, theme: Pick<Theme, "base" | "keys">, glow: Glow) =>
  readable(accent, textBackgrounds(theme, glow), primaryText(theme, glow));

/** The Accent for bars, knobs and the light at the edge. A light Theme's Accent is dark enough to read as text, which looks black in a thin line. */
export const lineAccent = (accent: string, theme: Pick<Theme, "base" | "keys">, glow: Glow) =>
  theme.base === "light" ? vibrant(accent, textBackgrounds(theme, glow)) : accent;

/** How much of the text colour lies under the pointed-at row of a menu. */
const HOVER = 0.08;

/** The backgrounds of a menu: its own, and the row pointed at. */
export const menuBackgrounds = (theme: Pick<Theme, "base" | "keys">, glow: Glow) => [
  theme.keys.surface,
  blend(primaryText(theme, glow), HOVER, theme.keys.surface),
];

/** The Accent as text in a menu: the chosen option of a dropdown, also while it is pointed at. */
export const menuAccent = (accent: string, theme: Pick<Theme, "base" | "keys">, glow: Glow) =>
  readable(accent, menuBackgrounds(theme, glow), primaryText(theme, glow));

export function accentVariables(accent: string, onAccent = onColor(accent)): Record<string, string> {
  return {
    "--k-accent-base": accent,
    "--k-accent-on-accent": onAccent,
    "--k-accent-hover": mix(accent, 88, "white"),
    "--k-accent-pressed": mix(accent, 88, "black"),
    "--k-accent-muted": mix(accent, 60, "black"),
    "--k-accent-subtle": mix(accent, 45, "black"),
    "--k-accent-glow-rgba": mix(accent, 18),
    "--k-accent-tint06": mix(accent, 6),
    "--k-accent-tint12": mix(accent, 10),
    "--k-accent-tint25": mix(accent, 25),
    "--k-accent-buffered-rgba": mix(accent, 25),
    "--k-accent-header-wash": mix(accent, 10),
  };
}

export function themeVariables(theme: Pick<Theme, "base" | "keys">, glow: Glow = "medium"): Record<string, string> {
  const { background, surface, glow1, glow2 } = theme.keys;
  const text = primaryText(theme, glow);
  const accent = fitAccent(theme.keys.accent, theme, glow);
  const onAccent = accent === theme.keys.accent ? theme.keys.onAccent : undefined;
  const muted = secondaryText(theme, glow);
  const share = GLOW[theme.base][glow] * 100;
  return {
    "--k-bg-base": background,
    "--k-bg-raised": surface,
    "--k-bg-overlay": mix(text, 6, surface),
    "--k-bg-sunken": mix(background, 90, "black"),
    "--k-bg-elevated": surface,
    "--k-fg-primary": text,
    "--k-fg-secondary": muted,
    "--k-fg-tertiary": mix(muted, 70, background),
    "--k-fg-disabled": mix(muted, 55, background),
    "--k-fg-inverse": background,
    "--k-hairline-subtle": mix(text, 11),
    "--k-hairline-default": mix(text, 14),
    "--k-hairline-strong": mix(text, 24),
    "--k-hairline-control": mix(text, 24),
    "--k-overlay-hover": mix(text, HOVER * 100),
    "--k-overlay-pressed": mix(text, 14),
    "--k-overlay-selected": mix(text, 9),
    "--k-overlay-scrim": mix(background, 72),
    "--k-overlay-scrim-heavy": mix(background, 80),
    "--k-skeleton-base": mix(text, 9),
    "--k-skeleton-shine": mix(text, 14),
    "--k-glow-1": mix(glow1, share),
    "--k-glow-2": mix(glow2, Math.round(share * SECOND)),
    "--k-blob-1": mix(glow1, share),
    "--k-blob-2": mix(glow2, share),
    ...accentVariables(accent, onAccent),
    "--k-accent-line": lineAccent(accent, theme, glow),
    "--k-accent-menu": menuAccent(accent, theme, glow),
  };
}

/** Corners and font, the same for every Theme. */
export function shapeVariables({ corners, font }: Pick<Settings, "corners" | "font">): Record<string, string> {
  const radius = RADIUS[corners] ?? RADIUS.slight;
  const family = FONTS.includes(font) && font ? `"${font}", system-ui, sans-serif` : null;
  return {
    "--k-radius-surface": `${radius}px`,
    ...(family && { "--k-font-ui": family, "--k-font-display": family }),
  };
}

let applied: string[] = [];

export function applyVariables(variables: Record<string, string>) {
  const style = document.documentElement.style;
  for (const name of applied) if (!(name in variables)) style.removeProperty(name);
  for (const [name, value] of Object.entries(variables)) style.setProperty(name, value);
  applied = Object.keys(variables);
}

const nearest = (radius: number) =>
  (Object.keys(RADIUS) as Corners[]).reduce((best, c) => (Math.abs(RADIUS[c] - radius) < Math.abs(RADIUS[best] - radius) ? c : best));

/** Settings from before M5, with what was showing kept showing. Returns the same object when there is nothing to move. */
export function migrateSettings(settings: Settings): Settings {
  const { themePreset, customTheme, ...rest } = settings;
  if (!themePreset && !customTheme) return settings;
  const next: Settings = { ...rest, themePreset: "", customTheme: null };
  const wear = (id: string, base: Theme["base"]) => {
    next.theme = base;
    next[base === "dark" ? "darkTheme" : "lightTheme"] = id;
  };
  const own = validTheme(customTheme);
  if (own) {
    const old = customTheme as { radius?: number; font?: string };
    next.themes = [...(settings.themes ?? []), { ...own, id: newThemeId() }];
    wear(next.themes.at(-1)!.id, own.base);
    // These belonged to the Theme before; now they are settings of their own.
    if (typeof old.radius === "number") next.corners = nearest(old.radius);
    if (typeof old.font === "string" && FONTS.includes(old.font)) next.font = old.font;
  } else if (PRESETS[themePreset]) wear(themePreset, PRESETS[themePreset].base);
  return next;
}

export const newThemeId = () => `own-${Date.now().toString(36)}${Math.random().toString(36).slice(2, 6)}`;
