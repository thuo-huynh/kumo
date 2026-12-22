/** Presets and the user's own Theme, applied as token overrides on top of dark or light. */

export const KEYS = ["background", "surface", "text", "outline", "accent"] as const;
export type Keys = Record<(typeof KEYS)[number], string>;

export interface Theme {
  name: string;
  base: "dark" | "light";
  keys: Keys;
  /** Exact token values, as the presets ship them. A custom Theme derives them from `keys`. */
  color?: Record<string, Record<string, string>>;
  radius?: number;
  font?: string;
}

export const FONTS = ["", "system-ui", "Segoe UI", "Arial", "Georgia", "Consolas"];

const files = import.meta.glob<Theme>("../../assets/themes/*.json", { eager: true, import: "default" });
export const PRESETS: Record<string, Theme> = Object.fromEntries(
  Object.entries(files).map(([path, theme]) => [path.split("/").pop()!.replace(".json", ""), theme]),
);

const COLOR = /^(#[0-9a-f]{3,8}|rgba?\([\d.,\s%]+\))$/i;
const HEX = /^#[0-9a-f]{6}$/i;

/** A Theme read from a file or the Settings, or null when it cannot be used. */
export function validTheme(value: unknown): Theme | null {
  const t = value as Partial<Theme> | null;
  if (!t || typeof t !== "object" || typeof t.name !== "string" || (t.base !== "dark" && t.base !== "light")) return null;
  if (!t.keys || !KEYS.every((k) => typeof t.keys![k] === "string" && HEX.test(t.keys![k]))) return null;
  const colors = Object.values(t.color ?? {}).flatMap((group) => Object.values(group));
  if (!colors.every((c) => typeof c === "string" && COLOR.test(c))) return null;
  if (t.radius !== undefined && !(typeof t.radius === "number" && t.radius >= 0 && t.radius <= 24)) return null;
  if (t.font !== undefined && !FONTS.includes(t.font)) return null;
  return t as Theme;
}

const kebab = (s: string) => s.replace(/[A-Z]/g, (c) => `-${c.toLowerCase()}`);
const mix = (a: string, percent: number, b = "transparent") => `color-mix(in srgb, ${a} ${percent}%, ${b})`;

/** Black or white, whichever reads better on this colour. */
export function onColor(hex: string): string {
  const [r, g, b] = [1, 3, 5].map((i) => parseInt(hex.slice(i, i + 2), 16));
  return r * 299 + g * 587 + b * 114 > 140_000 ? "#06121b" : "#ffffff";
}

export function accentVariables(accent: string): Record<string, string> {
  return {
    "--k-accent-base": accent,
    "--k-accent-on-accent": onColor(accent),
    "--k-accent-hover": mix(accent, 80, "white"),
    "--k-accent-pressed": mix(accent, 85, "black"),
    "--k-accent-muted": mix(accent, 60, "black"),
    "--k-accent-subtle": mix(accent, 45, "black"),
    "--k-accent-glow-rgba": mix(accent, 18),
    "--k-accent-tint06": mix(accent, 6),
    "--k-accent-tint12": mix(accent, 12),
    "--k-accent-tint25": mix(accent, 25),
    "--k-accent-buffered-rgba": mix(accent, 25),
    "--k-accent-header-wash": mix(accent, 10),
  };
}

function derived({ background, surface, text, outline }: Keys): Record<string, string> {
  return {
    "--k-bg-base": background,
    "--k-bg-raised": surface,
    "--k-bg-overlay": mix(text, 6, surface),
    "--k-bg-sunken": mix(background, 90, "black"),
    "--k-bg-elevated": mix(text, 10, surface),
    "--k-fg-primary": text,
    "--k-fg-secondary": mix(text, 75, background),
    "--k-fg-tertiary": mix(text, 55, background),
    "--k-fg-disabled": mix(text, 35, background),
    "--k-fg-inverse": background,
    "--k-hairline-subtle": mix(outline, 7),
    "--k-hairline-default": mix(outline, 11),
    "--k-hairline-strong": mix(outline, 17),
    "--k-hairline-control": mix(outline, 22),
    "--k-overlay-hover": mix(text, 5),
    "--k-overlay-pressed": mix(text, 9),
    "--k-overlay-selected": mix(text, 7),
    "--k-overlay-scrim": mix(background, 60),
    "--k-overlay-scrim-heavy": mix(background, 85),
    "--k-skeleton-base": mix(text, 6),
    "--k-skeleton-shine": mix(text, 12),
  };
}

export function themeVariables(theme: Theme): Record<string, string> {
  const variables: Record<string, string> = {};
  if (theme.color) {
    for (const [group, values] of Object.entries(theme.color)) {
      if (group === "accent") continue;
      for (const [name, value] of Object.entries(values)) variables[`--k-${group}-${kebab(name)}`] = value;
    }
  } else Object.assign(variables, derived(theme.keys));
  Object.assign(variables, accentVariables(theme.keys.accent));
  if (theme.radius !== undefined) {
    variables["--k-radius-surface"] = `${theme.radius}px`;
    variables["--k-radius-control"] = `${Math.round(theme.radius * 0.75)}px`;
  }
  if (theme.font) variables["--k-font-ui"] = variables["--k-font-display"] = `"${theme.font}", system-ui, sans-serif`;
  return variables;
}

let applied: string[] = [];

export function applyTheme(theme: Theme | null) {
  const style = document.documentElement.style;
  for (const name of applied) style.removeProperty(name);
  const variables = theme ? themeVariables(theme) : {};
  for (const [name, value] of Object.entries(variables)) style.setProperty(name, value);
  applied = Object.keys(variables);
}
