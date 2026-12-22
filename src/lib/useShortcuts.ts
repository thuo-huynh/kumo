import { useEffect } from "react";
import { usePlayer } from "../player/store";
import { useSettings } from "../stores/settings";
import { useUi } from "../stores/ui";
import { ACTIONS, bindings, claimedByTarget, combo, type Action } from "./shortcuts";

const VOLUME_STEP = 0.05;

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
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, []);
}
