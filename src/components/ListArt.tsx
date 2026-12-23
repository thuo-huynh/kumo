import type { Track } from "../lib/api";
import { Cover } from "./Cover";

/** A picture for a list of Tracks: the first four different covers in it. */
export function ListArt({ tracks, className = "" }: { tracks: Track[]; className?: string }) {
  const urls = [...new Set(tracks.slice(0, 40).flatMap((x) => (x.thumbnailUrl ? [x.thumbnailUrl] : [])))].slice(0, 4);
  if (urls.length < 4) return <Cover url={urls[0]} size={220} alt="" kind="playlist" fluid className={className} />;
  return (
    <span aria-hidden className={`grid aspect-square w-full grid-cols-2 grid-rows-2 overflow-hidden rounded-surface ${className}`}>
      {urls.map((url) => (
        <Cover key={url} url={url} size={110} alt="" className="!size-full !rounded-none" />
      ))}
    </span>
  );
}
