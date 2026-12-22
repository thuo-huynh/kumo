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
  className = "",
}: {
  url?: string;
  size: number;
  alt: string;
  kind?: keyof typeof PLACEHOLDER;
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
      className={`shrink-0 object-cover ${kind === "artist" ? "rounded-full" : "rounded-surface"} ${className}`}
      style={{ width: size, height: size }}
    />
  );
}
