import { useState } from "react";
import { coverUrl } from "../lib/api";
import album from "../../assets/placeholders/album-placeholder.svg";
import artist from "../../assets/placeholders/artist-placeholder.svg";
import playlist from "../../assets/placeholders/playlist-placeholder.svg";

const PLACEHOLDER = { album, artist, playlist };

export function Cover({
  url,
  size,
  alt,
  kind = "album",
  fluid,
  className = "",
}: {
  url?: string;
  size: number;
  alt: string;
  kind?: keyof typeof PLACEHOLDER;
  /** As wide as there is room, `size` being about how much that is. */
  fluid?: boolean;
  className?: string;
}) {
  const [failed, setFailed] = useState<string>();
  const src = url && failed !== url ? coverUrl(url, size) : PLACEHOLDER[kind];
  return (
    <img
      src={src}
      alt={alt}
      width={size}
      height={size}
      loading="lazy"
      decoding="async"
      onError={() => setFailed(url)}
      className={`object-cover ${fluid ? "aspect-square w-full" : "shrink-0"} ${kind === "artist" ? "rounded-full" : "rounded-surface"} ${className}`}
      style={fluid ? undefined : { width: size, height: size }}
    />
  );
}
