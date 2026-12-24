import { useMemo, type CSSProperties } from "react";
import { useActiveTheme, useSettings, useShown } from "../stores/settings";
import { findTheme, themeVariables } from "./theme";

/** The Visualizer is a dark stage: a light Theme lends it the dark one the user chose. */
export function useStage() {
  const active = useActiveTheme();
  const { themes, darkTheme, glow } = useSettings();
  const shown = useShown((s) => s.accent);
  return useMemo(() => {
    const light = active.base === "light";
    const theme = light ? findTheme({ themes }, darkTheme, "dark") : active;
    const { background, accent, glow2 } = theme.keys;
    return {
      night: background,
      accent: light ? accent : shown || accent,
      second: glow2,
      variables: light ? ({ ...themeVariables(theme, glow), color: "var(--k-fg-primary)", colorScheme: "dark" } as CSSProperties) : undefined,
    };
  }, [active, themes, darkTheme, glow, shown]);
}
