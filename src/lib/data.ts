/** The IPC for the user's own listening data; the rest of the door is in `api.ts`. */
import { call } from "./api";
import type { Play } from "../player/listen";

/** Fired after a listen is written, so open views can load it. */
export const HISTORY_CHANGED = "kumo:history";

export const dataApi = {
  recordPlay: (play: Play) =>
    call<void>("history_record", { play }).then(
      () => void window.dispatchEvent(new Event(HISTORY_CHANGED)),
      () => {},
    ),
  clearHistory: (from: number | null, to: number | null) => call<void>("history_clear", { from, to }),
  privateSession: () => call<boolean>("history_private_get").then((on) => on === true),
  setPrivateSession: (on: boolean) => call<void>("history_private_set", { on }),
};
