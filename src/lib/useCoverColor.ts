import { useQuery } from "@tanstack/react-query";
import { useActiveTheme, useSettings } from "../stores/settings";
import { api } from "./api";
import { washShare } from "./theme";

/** The colour a cover is known by, once it has been worked out. */
export function useCoverColor(url?: string | null): string | undefined {
  const { base } = useActiveTheme();
  return useQuery({
    queryKey: ["cover-color", url, base],
    queryFn: () => api.accentFromCover(url!, base).then((accent) => accent?.base ?? null, () => null),
    enabled: !!url,
    staleTime: Infinity,
  }).data ?? undefined;
}

/**
 * The background with as much of that colour as leaves every text of the Theme readable. It covers what is under it.
 * `own` is the colour of what has no cover.
 */
export function useCoverWash(url?: string | null, own?: string): string | undefined {
  const theme = useActiveTheme();
  const glow = useSettings((s) => s.glow);
  const color = useCoverColor(url) ?? own;
  return color && `color-mix(in srgb, ${color} ${Math.round(washShare(color, theme, glow) * 100)}%, var(--k-bg-base))`;
}
