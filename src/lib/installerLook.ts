/** The colours the installer wears: worked out here, where the Themes are, and left in a file it can read. */
import { api, type Settings } from "./api";
import { blend, onColor } from "./color";
import { findTheme, fitAccent, glowShare, primaryText, secondaryText } from "./theme";

const colours = (settings: Settings, base: "dark" | "light", own: string | null) => {
  const theme = findTheme(settings, base === "dark" ? settings.darkTheme : settings.lightTheme, base);
  const { background, surface, glow1, glow2, onAccent } = theme.keys;
  const accent = fitAccent(own ?? theme.keys.accent, theme, settings.glow);
  const share = glowShare(base, settings.glow);
  return {
    background,
    surface,
    text: primaryText(theme, settings.glow),
    muted: secondaryText(theme, settings.glow),
    accent,
    onAccent: accent === theme.keys.accent && onAccent ? onAccent : onColor(accent),
    // As they look at their middle, over the background.
    glow1: blend(glow1, share, background),
    glow2: blend(glow2, share, background),
  };
};

/** `own` is the Accent of the cover or the user's, when one is showing instead of the Theme's. */
export const installerLook = (settings: Settings, own: string | null) => ({
  mode: settings.theme,
  dark: colours(settings, "dark", own),
  light: colours(settings, "light", own),
});

export type InstallerLook = ReturnType<typeof installerLook>;

let kept = "";

/** Only when something in it changed. A file that cannot be written costs the installer its colours, nothing else. */
export function keepInstallerLook(settings: Settings, own: string | null) {
  const look = installerLook(settings, own);
  const next = JSON.stringify(look);
  if (next === kept) return;
  kept = next;
  api.saveInstallerLook(look).catch(() => {
    kept = "";
  });
}
