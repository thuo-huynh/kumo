import HeartIcon from "../assets/icons/heart-filled.svg?react";
import type { Playlist } from "../lib/api";
import { Cover } from "./Cover";

/** The cover of a Library playlist: its own, or put together from its first Tracks. `fluid` fills the width there is. */
export function PlaylistArt({ playlist, size, fluid }: { playlist: Playlist; size: number; fluid?: boolean }) {
  const box = fluid ? undefined : { width: size, height: size };
  const shape = `overflow-hidden rounded-surface ${fluid ? "aspect-square w-full" : "shrink-0"}`;
  if (playlist.isLiked)
    return (
      <span aria-hidden className={`flex items-center justify-center bg-accent text-accent-on ${shape}`} style={box}>
        <HeartIcon className="size-[36%]" />
      </span>
    );
  if ((playlist.covers?.length ?? 0) >= 4)
    return (
      <span aria-hidden className={`grid grid-cols-2 grid-rows-2 ${shape}`} style={box}>
        {playlist.covers!.slice(0, 4).map((url) => (
          <Cover key={url} url={url} size={size / 2} alt="" className="!size-full !rounded-none" />
        ))}
      </span>
    );
  return <Cover url={playlist.thumbnailUrl ?? undefined} size={size} alt="" kind="playlist" fluid={fluid} />;
}
