/** The visitor's Theme: the same colours, worked out the same way, as in the app. */
import { applyVariables, themeVariables } from "../../src/lib/theme";
import { DEFAULT_THEME, PRESETS } from "../../src/lib/themes";

const KEY = "kumo-look";

export function wornTheme(): string {
  try {
    const { id } = JSON.parse(localStorage.getItem(KEY) ?? "{}");
    return id in PRESETS ? id : DEFAULT_THEME.dark;
  } catch {
    return DEFAULT_THEME.dark;
  }
}

export function wearTheme(id: string) {
  const { base, keys } = PRESETS[id];
  const variables = themeVariables({ base, keys });
  document.documentElement.dataset.theme = base;
  applyVariables(variables);
  try {
    // public/worn.js reads this before the first paint.
    localStorage.setItem(KEY, JSON.stringify({ id, base, variables }));
  } catch {
    // Storage is off: the Theme lasts until the page is left.
  }
}
