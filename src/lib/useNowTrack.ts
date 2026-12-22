import { currentTrack } from "./queue";
import { usePlayer } from "../player/store";

export const useNowTrack = () => usePlayer((s) => currentTrack(s.queue));
