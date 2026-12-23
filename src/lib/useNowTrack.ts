import { currentTrack } from "./queue";
import { useShownTrack } from "./stations";
import { usePlayer } from "../player/store";

/** What plays now, as it is shown. */
export const useNowTrack = () => useShownTrack(usePlayer((s) => currentTrack(s.queue)));
