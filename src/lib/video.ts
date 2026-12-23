/** Which Track is watched, and as which video (ADR-0021). */
import { create } from "zustand";
import { call, type StreamInfo, type Track } from "./api";
import { originOf } from "./origin";

export const videoApi = {
  hasPicture: (videoId: string) => call<boolean>("video_has_picture", { videoId }),
  stream: (videoId: string, fresh: boolean) => call<StreamInfo>("video_stream", { videoId, fresh }),
  find: (track: Track) => call<{ sure: Track | null; others: Track[] }>("video_find", { track }),
};

export const useVideo = create(() => ({
  /** Pictures are shown where there are any. */
  on: false,
  /** The Track the user turned pictures on for: only it may change to its music video by itself. */
  askedFor: null as string | null,
  /** The music video that stands in for a song without a picture, its sound too. */
  instead: null as { of: string; video: Track } | null,
}));

export const canWatch = (track: Track) => ["youtube", "heard", "spotify"].includes(originOf(track.videoId));

/** The video to load for `id`: its own, unless its music video stands in and is watched. */
export function playedFor(id: string) {
  const { on, instead } = useVideo.getState();
  if (instead?.of !== id) return id;
  if (on) return instead.video.videoId;
  // Played again with the pictures off: the song itself.
  useVideo.setState({ instead: null });
  return id;
}
