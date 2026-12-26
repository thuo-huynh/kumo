import { useEffect } from "react";
import { preview, usePreview } from "../player/preview";
import { usePlayer } from "../player/store";
import { clampScale, updateSettings, useSettings } from "../stores/settings";
import { useUi } from "../stores/ui";
import { togglePreview } from "./hold";
import { ACTIONS, bindings, claimedByTarget, combo, type Action } from "./shortcuts";

/** Escape in the open list of a dropdown closes that list only, not the page or dialog around it. Cancelling the event would keep the list open. */
window.addEventListener(
  "keydown",
  (e) => {
    if (e.key === "Escape" && e.target instanceof HTMLOptionElement) e.stopImmediatePropagation();
  },
  true,
);

const VOLUME_STEP = 0.05;
const SCALE_STEP = 10;

const zoom = (by: number) => void updateSettings({ uiScale: clampScale(clampScale(useSettings.getState().uiScale) + by) });

export function run(action: Action) {
  const player = usePlayer.getState();
  const ui = useUi.getState();
  const actions: Record<Action, () => void> = {
    palette: () => useUi.setState({ palette: !ui.palette }),
    toggle: player.toggle,
    next: player.next,
    previous: player.previous,
    mute: player.toggleMute,
    volumeUp: () => player.setVolume(player.volume + VOLUME_STEP),
    volumeDown: () => player.setVolume(player.volume - VOLUME_STEP),
    nowPlaying: () => useUi.setState({ nowPlaying: !ui.nowPlaying }),
    queue: () => useUi.setState({ queueOpen: !ui.queueOpen }),
    miniPlayer: () => useUi.setState({ mini: ui.mini ? null : "strip" }),
    sidebar: () => void updateSettings({ sidebarCollapsed: !useSettings.getState().sidebarCollapsed }),
    zoomIn: () => zoom(SCALE_STEP),
    zoomOut: () => zoom(-SCALE_STEP),
    zoomReset: () => void updateSettings({ uiScale: 100 }),
    preview: togglePreview,
  };
  actions[action]();
}

export function useShortcuts() {
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      const pressed = combo(e);
      if (!pressed || e.defaultPrevented || claimedByTarget(e.target, pressed)) return;
      const bound = bindings(useSettings.getState().shortcuts);
      const action = ACTIONS.find((a) => bound[a] === pressed);
      if (!action) return;
      e.preventDefault();
      run(action);
    };
    // Before anything open sees it: Escape ends a preview and closes nothing.
    const onEscape = (e: KeyboardEvent) => {
      if (e.key !== "Escape" || !usePreview.getState().track) return;
      e.preventDefault();
      e.stopImmediatePropagation();
      preview.stop();
    };
    window.addEventListener("keydown", onEscape, true);
    window.addEventListener("keydown", onKey);
    window.addEventListener("blur", preview.stop);
    return () => {
      window.removeEventListener("keydown", onEscape, true);
      window.removeEventListener("keydown", onKey);
      window.removeEventListener("blur", preview.stop);
    };
  }, []);
}
