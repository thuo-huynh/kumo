import { isTauri } from "@tauri-apps/api/core";
import { useEffect, useState } from "react";
import { api, type Accent } from "./api";
import { currentTrack } from "./queue";
import { usePlayer } from "../player/store";
import { activeTheme, resolvedTheme, useSettings } from "../stores/settings";
import { applyTheme } from "./theme";

const VARIABLES: Record<keyof Accent, string> = {
  base: "--k-accent-base",
  onAccent: "--k-accent-on-accent",
  hover: "--k-accent-hover",
  pressed: "--k-accent-pressed",
  muted: "--k-accent-muted",
  subtle: "--k-accent-subtle",
  glow: "--k-accent-glow-rgba",
  tint06: "--k-accent-tint06",
  tint12: "--k-accent-tint12",
  tint25: "--k-accent-tint25",
  buffered: "--k-accent-buffered-rgba",
  headerWash: "--k-accent-header-wash",
};

/** `null` returns to the fixed Sky tokens from the stylesheet. */
export function applyAccent(accent: Accent | null) {
  const style = document.documentElement.style;
  for (const [key, variable] of Object.entries(VARIABLES)) {
    if (accent) style.setProperty(variable, accent[key as keyof Accent]);
    else style.removeProperty(variable);
  }
  // The window and tray icons follow; outside the app there are none.
  if (isTauri()) {
    const color = accent?.base ?? activeTheme()?.keys.accent ?? "#7cd4ff";
    api.iconAccent(color).catch(() => {});
  }
  // Without a cover Accent, a Theme's own comes back.
  if (!accent) applyTheme(activeTheme());
}

export function useAccentFromCover() {
  const cover = usePlayer((s) => currentTrack(s.queue)?.thumbnailUrl);
  const mode = useSettings((s) => s.accentMode);
  const theme = useSettings((s) => s.theme);
  const [, setSystemChange] = useState(0);
  const own = useSettings((s) => s.customTheme ?? s.themePreset);
  const resolved = activeTheme()?.base ?? resolvedTheme(theme);

  useEffect(() => {
    const media = window.matchMedia?.("(prefers-color-scheme: dark)");
    const changed = () => setSystemChange((n) => n + 1);
    media?.addEventListener("change", changed);
    return () => media?.removeEventListener("change", changed);
  }, []);

  useEffect(() => {
    let stale = false;
    if (mode !== "album" || !cover) {
      applyAccent(null);
      return;
    }
    api.accentFromCover(cover, resolved).then(
      (accent) => !stale && applyAccent(accent),
      () => !stale && applyAccent(null),
    );
    return () => {
      stale = true;
    };
  }, [cover, mode, resolved, own]);
}
