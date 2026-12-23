import { useQueryClient } from "@tanstack/react-query";
import type { TFunction } from "i18next";
import { useRef, type ReactNode } from "react";
import { useTranslation } from "react-i18next";
import { Link } from "react-router";
import type { CatalogItem, ShelfItem, Track } from "../lib/api";
import { prefetchItem } from "../lib/queries";
import { usePlayer } from "../player/store";
import { Cover } from "./Cover";
import { PlaylistArt } from "./PlaylistArt";
import { trackContext, TrackMenu } from "./TrackMenu";
import { SectionTitle } from "./ui";

const HOVER_MS = 150;

export function describe(item: ShelfItem, t: TFunction) {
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

/** Plays a Track card from the list it is in. */
export function playFrom(item: Track, tracks: Track[]) {
  const at = tracks.findIndex((x) => x.videoId === item.videoId);
  usePlayer.getState().playQueue(at < 0 ? [item] : tracks, Math.max(at, 0));
}

/** A cover with two lines under it, as wide as its column. */
export function CardBody({
  title,
  sub,
  url,
  kind,
  art,
}: {
  title: string;
  sub?: ReactNode;
  url?: string | null;
  kind?: "album" | "artist" | "playlist";
  /** In place of the cover. */
  art?: ReactNode;
}) {
  return (
    <span className={`block transition-opacity group-hover/card:opacity-85 ${kind === "artist" ? "text-center" : ""}`}>
      {art ?? <Cover url={url ?? undefined} size={220} alt="" kind={kind} fluid />}
      <span className="mt-3 block truncate text-[14px] leading-[1.4] font-semibold">{title}</span>
      <span className="block truncate text-[13px] text-fg-secondary">{sub}</span>
    </span>
  );
}

/** `tracks` is the list a Track card plays from. */
export function Card({ item, tracks = [] }: { item: ShelfItem; tracks?: Track[] }) {
  const { t } = useTranslation();
  const client = useQueryClient();
  const timer = useRef<ReturnType<typeof setTimeout>>(undefined);
  const { title, sub, to } = describe(item, t);
  const kind = item.type === "artist" ? "artist" : item.type === "playlist" || item.type === "library" ? "playlist" : "album";
  const art = item.type === "library" ? <PlaylistArt playlist={item} size={220} fluid /> : undefined;
  const body = <CardBody title={title} sub={sub} url={item.thumbnailUrl} kind={kind} art={art} />;

  if (item.type === "track") {
    return (
      <div className="group/card relative min-w-0" {...trackContext(item)}>
        <button type="button" className="block w-full rounded-surface text-left" onClick={() => playFrom(item, tracks)}>
          {body}
        </button>
        <div className="absolute top-1.5 right-1.5 rounded-full bg-bg-base/85 opacity-0 group-focus-within/card:opacity-100 group-hover/card:opacity-100 has-data-[state=open]:opacity-100">
          <TrackMenu track={item} />
        </div>
      </div>
    );
  }
  return (
    <Link
      to={to}
      className="group/card block min-w-0 rounded-surface"
      onMouseEnter={() => {
        timer.current = setTimeout(() => item.type !== "library" && prefetchItem(client, item), HOVER_MS);
      }}
      onMouseLeave={() => clearTimeout(timer.current)}
    >
      {body}
    </Link>
  );
}

export const cardGrid = "grid grid-cols-[repeat(auto-fill,minmax(156px,1fr))] gap-x-[22px] gap-y-7";

/** One row that scrolls sideways when it holds more than fits. */
export function Shelf({ title, items, more }: { title: string; items: ShelfItem[]; more?: ReactNode }) {
  const tracks = items.filter((i) => i.type === "track");
  return (
    <section aria-label={title}>
      <SectionTitle more={more}>{title}</SectionTitle>
      <div className="grid auto-cols-[max(156px,calc((100%-110px)/6))] grid-flow-col gap-[22px] overflow-x-auto pb-2 max-[1199px]:auto-cols-[max(148px,calc((100%-66px)/4))]">
        {items.map((item, i) => (
          <Card key={i} item={item} tracks={tracks} />
        ))}
      </div>
    </section>
  );
}

export function Grid({ items }: { items: CatalogItem[] }) {
  return (
    <div className={cardGrid}>
      {items.map((item, i) => (
        <Card key={i} item={item} />
      ))}
    </div>
  );
}
