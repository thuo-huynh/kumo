import { useQueryClient } from "@tanstack/react-query";
import type { TFunction } from "i18next";
import { useEffect, useRef, useState, type CSSProperties, type ReactNode } from "react";
import { useTranslation } from "react-i18next";
import { Link } from "react-router";
import PlayIcon from "../assets/icons/play.svg?react";
import BackIcon from "../assets/icons/chevron-left.svg?react";
import ForwardIcon from "../assets/icons/chevron-right.svg?react";
import type { CatalogItem, ShelfItem, Track } from "../lib/api";
import { holdToPreview } from "../lib/hold";
import { canPlay, firstTrack, usePlayItem } from "../lib/playItem";
import { prefetchItem } from "../lib/queries";
import { useCoverColor } from "../lib/useCoverColor";
import { usePlayer } from "../player/store";
import { Cover } from "./Cover";
import { PlaylistArt } from "./PlaylistArt";
import { trackContext, TrackMenu } from "./TrackMenu";
import { IconButton, SectionTitle } from "./ui";

const HOVER_MS = 150;

/** The round button that plays, in the Accent. */
export const playFill =
  "flex shrink-0 items-center justify-center rounded-full bg-accent text-accent-on transition-[translate,scale,opacity,background-color] duration-300 ease-[cubic-bezier(.2,.8,.2,1)] hover:bg-accent-hover motion-reduce:transition-none active:scale-[.96]";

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

/** What rises while the pointer or the keyboard is on a card: the cover, and the button over it. Only `translate` and `scale` move (ADR-0004). */
const lift =
  // Kept as one picture while it moves, so it is not drawn anew and sharpened at the end.
  "transition-[translate,scale] group-hover/card:will-change-[translate,scale] duration-300 ease-[cubic-bezier(.2,.8,.2,1)] group-focus-within/card:-translate-y-1.5 group-focus-within/card:scale-[1.035] group-hover/card:-translate-y-1.5 group-hover/card:scale-[1.035] motion-reduce:!translate-none motion-reduce:!scale-none motion-reduce:transition-none";

/**
 * A cover that rises over its shadow and a soft light in its own colour. Both are drawn once and only fade in.
 * The colour is worked out the first time the pointer is there.
 */
function Lifted({ url, round, children }: { url?: string | null; round: boolean; children: ReactNode }) {
  const [met, setMet] = useState(false);
  const color = useCoverColor(met ? url : undefined);
  const shape = round ? "rounded-full" : "rounded-surface";
  const fade = "pointer-events-none absolute inset-0 transition-opacity duration-300";
  const onHover = "opacity-0 group-focus-within/card:opacity-100 group-hover/card:opacity-100";
  return (
    <span className={`relative block ${lift}`} onPointerEnter={() => setMet(true)}>
      <span aria-hidden className={`shadow-[0_18px_36px_-8px_rgba(0,0,0,.6)] ${shape} ${fade} ${onHover}`} />
      <span aria-hidden className={`${fade} ${color ? "" : "!opacity-0"}`}>
        <span
          className={`shadow-[0_14px_40px_-6px_var(--light)] ${shape} ${fade} ${onHover}`}
          style={{ "--light": color ? `color-mix(in srgb, ${color} 55%, transparent)` : "transparent" } as CSSProperties}
        />
      </span>
      <span className="relative block [&>img]:block">{children}</span>
      <span aria-hidden className={`border border-hairline-strong ${shape} ${fade} ${onHover}`} />
    </span>
  );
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
    <span className={`block ${kind === "artist" ? "text-center" : ""}`}>
      <Lifted url={url} round={kind === "artist"}>
        {art ?? <Cover url={url ?? undefined} size={220} alt="" kind={kind} fluid />}
      </Lifted>
      <span className="relative mt-3 block truncate text-[14px] leading-[1.4] font-semibold">{title}</span>
      <span className="relative block truncate text-[13px] text-fg-secondary">{sub}</span>
    </span>
  );
}

/** Over the cover of a card, while the pointer or the keyboard is on it. */
function PlayOver({ title, onPlay }: { title: string; onPlay: () => void }) {
  const { t } = useTranslation();
  return (
    <div className={`pointer-events-none absolute inset-x-0 top-0 aspect-square ${lift}`}>
      <button
        type="button"
        aria-label={t("track.play", { title })}
        className={`pointer-events-auto absolute right-3 bottom-3 size-12 translate-y-1.5 opacity-0 shadow-[0_6px_18px_rgba(0,0,0,.35)] group-focus-within/card:translate-y-0 group-focus-within/card:opacity-100 group-hover/card:translate-y-0 group-hover/card:opacity-100 ${playFill}`}
        onClick={onPlay}
      >
        <PlayIcon className="size-5" />
      </button>
    </div>
  );
}

/** `tracks` is the list a Track card plays from. */
export function Card({ item, tracks = [] }: { item: ShelfItem; tracks?: Track[] }) {
  const { t } = useTranslation();
  const client = useQueryClient();
  const playItem = usePlayItem();
  const timer = useRef<ReturnType<typeof setTimeout>>(undefined);
  const { title, sub, to } = describe(item, t);
  const kind = item.type === "artist" ? "artist" : item.type === "playlist" || item.type === "library" ? "playlist" : "album";
  const art = item.type === "library" ? <PlaylistArt playlist={item} size={220} fluid /> : undefined;
  const body = <CardBody title={title} sub={sub} url={item.thumbnailUrl} kind={kind} art={art} />;

  if (item.type === "track") {
    return (
      <div className="group/card relative min-w-0 hover:z-10" {...trackContext(item)} {...holdToPreview(() => item)}>
        <button type="button" data-holds className="block w-full rounded-surface text-left" onClick={() => playFrom(item, tracks)}>
          {body}
        </button>
        <div className="absolute top-1.5 right-1.5 rounded-full bg-bg-base/85 opacity-0 group-focus-within/card:opacity-100 group-hover/card:opacity-100 has-data-[state=open]:opacity-100">
          <TrackMenu track={item} />
        </div>
        <span aria-hidden className={`pointer-events-none absolute inset-x-0 top-0 aspect-square ${lift}`}>
          <span className={`absolute right-3 bottom-3 size-12 translate-y-1.5 opacity-0 shadow-[0_6px_18px_rgba(0,0,0,.35)] group-hover/card:translate-y-0 group-hover/card:opacity-100 ${playFill}`}>
            <PlayIcon className="size-5" />
          </span>
        </span>
      </div>
    );
  }
  return (
    <div
      className="group/card relative min-w-0 hover:z-10"
      {...holdToPreview(() => firstTrack(client, item))}
      onMouseEnter={() => {
        timer.current = setTimeout(() => item.type !== "library" && prefetchItem(client, item), HOVER_MS);
      }}
      onMouseLeave={() => clearTimeout(timer.current)}
    >
      <Link to={to} data-holds className="block rounded-surface">
        {body}
      </Link>
      {canPlay(item) && <PlayOver title={title} onPlay={() => void playItem(item, title)} />}
    </div>
  );
}

export const cardGrid = "grid grid-cols-[repeat(auto-fill,minmax(156px,1fr))] gap-x-[22px] gap-y-7";

/** Whether a row can scroll to either side. */
function useScrollSides(count: number) {
  const row = useRef<HTMLDivElement>(null);
  const [sides, setSides] = useState({ back: false, forward: false });
  useEffect(() => {
    const el = row.current;
    if (!el) return;
    const look = () => {
      const back = el.scrollLeft > 4;
      const forward = el.scrollLeft + el.clientWidth < el.scrollWidth - 4;
      setSides((s) => (s.back === back && s.forward === forward ? s : { back, forward }));
    };
    look();
    el.addEventListener("scroll", look, { passive: true });
    window.addEventListener("resize", look);
    return () => {
      el.removeEventListener("scroll", look);
      window.removeEventListener("resize", look);
    };
  }, [count]);
  const page = (by: number) => row.current?.scrollBy({ left: by * row.current.clientWidth * 0.9, behavior: calm() ? "auto" : "smooth" });
  return { row, sides, page };
}

const calm = () => window.matchMedia("(prefers-reduced-motion: reduce)").matches;

/** A card for what is not of the Catalog: a page of Kumo's own, with the Tracks it plays. */
export function ListCard({ to, title, sub, art, onPlay }: { to: string; title: string; sub?: string; art: ReactNode; onPlay?: () => void }) {
  return (
    <div className="group/card relative min-w-0 hover:z-10">
      <Link to={to} className="block rounded-surface">
        <CardBody title={title} sub={sub} art={art} />
      </Link>
      {onPlay && <PlayOver title={title} onPlay={onPlay} />}
    </div>
  );
}

export function Shelf({ title, items, more }: { title: string; items: ShelfItem[]; more?: ReactNode }) {
  const tracks = items.filter((i) => i.type === "track");
  return (
    <CardRow title={title} count={items.length} more={more}>
      {items.map((item, i) => (
        <Card key={i} item={item} tracks={tracks} />
      ))}
    </CardRow>
  );
}

/** One row of cards. When it holds more than fits, two buttons by its title turn it like a page. */
export function CardRow({ title, count, more, children }: { title: string; count: number; more?: ReactNode; children: ReactNode }) {
  const { t } = useTranslation();
  const { row, sides, page } = useScrollSides(count);
  const turn = (by: number, label: string, Icon: typeof BackIcon, on: boolean) => (
    <IconButton label={`${label}: ${title}`} disabled={!on} className="!size-7 self-center" onClick={() => page(by)}>
      <Icon className="size-4" />
    </IconButton>
  );
  return (
    <section aria-label={title}>
      <SectionTitle
        more={
          (more || sides.back || sides.forward) && (
            <span className="flex shrink-0 items-center gap-2">
              {more}
              {(sides.back || sides.forward) && (
                <span className="flex">
                  {turn(-1, t("shelf.back"), BackIcon, sides.back)}
                  {turn(1, t("shelf.forward"), ForwardIcon, sides.forward)}
                </span>
              )}
            </span>
          )
        }
      >
        {title}
      </SectionTitle>
      <div
        ref={row}
        className="grid auto-cols-[max(150px,calc((100%-90px)/6))] grid-flow-col -mx-4 -mt-4 -mb-8 gap-[18px] overflow-x-auto px-4 pt-4 pb-8 [scrollbar-width:none] max-[1199px]:auto-cols-[max(148px,calc((100%-54px)/4))]"
      >
        {children}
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
