import { useQueryClient } from "@tanstack/react-query";
import type { TFunction } from "i18next";
import { useRef, type ReactNode } from "react";
import { useTranslation } from "react-i18next";
import { Link } from "react-router";
import type { CatalogItem, ShelfItem, Track } from "../lib/api";
import { prefetchItem } from "../lib/queries";
import { usePlayer } from "../player/store";
import { Cover } from "./Cover";
import { TrackMenu } from "./TrackList";

const HOVER_MS = 150;

function describe(item: ShelfItem, t: TFunction) {
  switch (item.type) {
    case "track":
      return { title: item.title, sub: item.artists.join(", "), to: "" };
    case "album":
      return {
        title: item.title,
        sub: [t(`kind.${item.kind}`), item.artists.join(", "), item.year].filter(Boolean).join(" · "),
        to: `/album/${item.browseId}`,
      };
    case "artist":
      return { title: item.name, sub: t("kind.artist"), to: `/artist/${item.channelId}` };
    case "library":
      return {
        title: item.isLiked ? t("library.liked") : item.name,
        sub: t("track.count", { count: item.trackCount }),
        to: item.isLiked ? "/liked" : `/library/playlist/${item.id}`,
      };
    case "playlist":
      return { title: item.title, sub: item.author ?? t("kind.playlist"), to: `/playlist/${item.playlistId}` };
  }
}

/** `tracks` is the list a Track card plays from. */
export function Card({ item, tracks = [] }: { item: ShelfItem; tracks?: Track[] }) {
  const { t } = useTranslation();
  const client = useQueryClient();
  const timer = useRef<ReturnType<typeof setTimeout>>(undefined);
  const { title, sub, to } = describe(item, t);
  const art = (
    <Cover
      url={item.thumbnailUrl ?? undefined}
      size={160}
      alt={title}
      kind={
        item.type === "artist" ? "artist" : item.type === "playlist" || item.type === "library" ? "playlist" : "album"
      }
    />
  );
  const body: ReactNode = (
    <>
      {art}
      <span className="mt-2 block truncate font-semibold">{title}</span>
      <span className="block truncate text-[13px] text-fg-secondary">{sub}</span>
    </>
  );
  const className = "block w-40 text-left";

  if (item.type === "track") {
    return (
      <div className="relative w-40 shrink-0">
        <button
          type="button"
          className={className}
          onClick={() => {
            const at = tracks.findIndex((x) => x.videoId === item.videoId);
            usePlayer.getState().playQueue(at < 0 ? [item] : tracks, Math.max(at, 0));
          }}
        >
          {body}
        </button>
        <div className="absolute top-1 right-1 rounded-control bg-overlay-scrim-heavy">
          <TrackMenu track={item} />
        </div>
      </div>
    );
  }
  return (
    <Link
      to={to}
      className={`${className} shrink-0`}
      onMouseEnter={() => {
        timer.current = setTimeout(() => item.type !== "library" && prefetchItem(client, item), HOVER_MS);
      }}
      onMouseLeave={() => clearTimeout(timer.current)}
    >
      {body}
    </Link>
  );
}

export function Shelf({ title, items }: { title: string; items: ShelfItem[] }) {
  const tracks = items.filter((i) => i.type === "track");
  return (
    <section className="mt-8">
      <h2 className="mb-3 font-display text-[22px] font-bold">{title}</h2>
      <div className="flex gap-4 overflow-x-auto pb-2">
        {items.map((item, i) => (
          <Card key={i} item={item} tracks={tracks} />
        ))}
      </div>
    </section>
  );
}

export function Grid({ items }: { items: CatalogItem[] }) {
  return (
    <div className="mt-5 flex flex-wrap gap-4">
      {items.map((item, i) => (
        <Card key={i} item={item} />
      ))}
    </div>
  );
}
