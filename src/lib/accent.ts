import { isTauri } from "@tauri-apps/api/core";
import { useEffect } from "react";
import { usePlayer } from "../player/store";
import { showCoverAccent, useActiveTheme, useSettings, useShown } from "../stores/settings";
import { api } from "./api";
import { colourless, lively } from "./color";
import { currentTrack } from "./queue";

/** Colours the app with the cover of what is playing, when the Settings ask for that. */
export function useAccentFromCover() {
  const cover = usePlayer((s) => currentTrack(s.queue)?.thumbnailUrl);
  const mode = useSettings((s) => s.accentMode);
  const { base } = useActiveTheme();

  useEffect(() => {
    if (mode !== "album" || !cover) return showCoverAccent(null);
    let stale = false;
    api.accentFromCover(cover, base).then(
      // A black-and-white cover has no colour to give; the Theme's own stays.
      (accent) => !stale && showCoverAccent(colourless(accent.base) ? null : lively(accent.base)),
      () => !stale && showCoverAccent(null),
    );
    return () => {
      stale = true;
    };
  }, [cover, mode, base]);

  // The window and tray icons follow; outside the app there are none.
  const accent = useShown((s) => s.accent);
  useEffect(() => {
    if (isTauri() && accent) api.iconAccent(accent).catch(() => {});
  }, [accent]);
}
