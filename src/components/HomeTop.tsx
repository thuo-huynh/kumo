/** What Home opens with besides its shelves: what is playing, and the way into the Library. */
import type { ReactNode } from "react";
import { useTranslation } from "react-i18next";
import { Link } from "react-router";
import PauseIcon from "../assets/icons/pause.svg?react";
import PlayIcon from "../assets/icons/play.svg?react";
import type { Track } from "../lib/api";
import { canPlay, usePlayItem } from "../lib/playItem";
import { usePlaylists, useSavedAlbums } from "../lib/queries";
import { useCoverWash } from "../lib/useCoverColor";
import type { Shortcut } from "../lib/useHome";
import { usePlayer } from "../player/store";
import { useUi } from "../stores/ui";
import { describe, playFill } from "./Card";
import { Cover } from "./Cover";
import { PlaylistArt } from "./PlaylistArt";
import { caps, Tip } from "./ui";

export function partOfDay(hour: number): "morning" | "afternoon" | "evening" | "night" {
  if (hour >= 5 && hour < 12) return "morning";
  if (hour >= 12 && hour < 17) return "afternoon";
  return hour >= 17 && hour < 22 ? "evening" : "night";
}

const HELLO_META = "font-mono text-[11px] leading-[1.65] tracking-[0.12em] text-fg-secondary uppercase";

/** The time of the day, then the day and what the Library holds. */
export function Greeting({ children }: { children?: ReactNode }) {
  const { t, i18n } = useTranslation();
  const now = new Date();
  const part = partOfDay(now.getHours());
  const playlists = (usePlaylists().data ?? []).filter((p) => !p.isLiked).length;
  const albums = useSavedAlbums().data?.length ?? 0;
  return (
    <header className="flex items-end justify-between gap-x-8 gap-y-3 max-[1099px]:flex-wrap">
      <h1 className="pb-1 font-display text-[clamp(32px,3.9vw,56px)] leading-[1.05] font-extrabold tracking-[-0.045em]">
        {t(`homePage.hello.${part}`)} <span className="font-light">{t("homePage.whatToPlay")}</span>
      </h1>
      <div className="flex shrink-0 items-center gap-4 pb-2">
        <p className={`text-right max-[1099px]:text-left ${HELLO_META}`}>
          {now.toLocaleDateString(i18n.language, { weekday: "long", day: "numeric", month: "long" })}
          {playlists + albums > 0 && (
            <span className="block">
              {t("homePage.holds", { playlists, albums })}
            </span>
          )}
        </p>
        {children}
      </div>
    </header>
  );
}

/** A wide card on the colour of its cover, with one large button. */
export function HeroCard({
  name,
  label,
  title,
  sub,
  url,
  art,
  playing,
  onPlay,
  onOpen,
  openLabel,
  children,
}: {
  /** What the section is called for screen readers. */
  name: string;
  label: string;
  title: string;
  sub: string;
  url?: string;
  /** In place of the cover. */
  art?: ReactNode;
  playing?: boolean;
  onPlay: () => void;
  onOpen: () => void;
  openLabel: string;
  /** More buttons under the text. */
  children?: ReactNode;
}) {
  const { t } = useTranslation();
  const wash = useCoverWash(url);
  const play = t(playing ? "player.pause" : "player.play");
  return (
    <section
      aria-label={name}
      className="flex min-h-[216px] items-center gap-8 overflow-hidden rounded-surface border border-hairline-default bg-bg-raised p-6"
      style={wash ? { backgroundImage: `linear-gradient(90deg, ${wash}, transparent 78%)` } : undefined}
    >
      <button type="button" aria-label={openLabel} className="size-[168px] shrink-0 rounded-surface transition-[scale] duration-300 ease-[cubic-bezier(.2,.8,.2,1)] hover:scale-[1.03] motion-reduce:!scale-none" onClick={onOpen}>
        {art ?? <Cover url={url} size={168} alt="" />}
      </button>
      <div key={title} className="arrive min-w-0 flex-1">
        <p className={caps}>{label}</p>
        <h2 className="mt-2.5 line-clamp-2 pb-1 font-display text-[clamp(26px,2.8vw,40px)] leading-[1.12] font-extrabold tracking-[-0.035em]">{title}</h2>
        <p className="mt-1.5 truncate text-[15px] text-fg-secondary">{sub}</p>
        {children && <div className="mt-4 flex flex-wrap items-center gap-2.5">{children}</div>}
      </div>
      <Tip label={play}>
        <button type="button" aria-label={play} className={`mr-1 size-14 ${playFill}`} onClick={onPlay}>
          {playing ? <PauseIcon className="size-6" /> : <PlayIcon className="size-6" />}
        </button>
      </Tip>
    </section>
  );
}

/** The Track playing, or the one the Queue stopped at. */
export function NowHero({ track }: { track: Track }) {
  const { t } = useTranslation();
  const playing = usePlayer((s) => s.status === "playing" || s.status === "loading");
  const label = t(playing ? "homePage.now" : "homePage.next");
  return (
    <HeroCard
      name={label}
      label={label}
      title={track.title}
      sub={track.artists.join(", ")}
      url={track.thumbnailUrl}
      playing={playing}
      onPlay={() => usePlayer.getState().toggle()}
      onOpen={() => useUi.setState({ nowPlaying: true })}
      openLabel={t("nowPlaying.open")}
    />
  );
}

function ShortcutTile({ item }: { item: Shortcut }) {
  const { t } = useTranslation();
  const playItem = usePlayItem();
  const { title, to } = describe(item, t);
  return (
    <div className="group/tile relative">
      <Link
        to={to}
        className="flex h-14 items-center gap-3.5 overflow-hidden rounded-surface border border-hairline-default bg-bg-raised pr-4 transition-colors group-hover/tile:border-hairline-control group-hover/tile:bg-overlay-hover"
      >
        <span className="-ml-px shrink-0">
          {item.type === "library" ? <PlaylistArt playlist={item} size={56} /> : <Cover url={item.thumbnailUrl ?? undefined} size={56} alt="" />}
        </span>
        <span className="line-clamp-2 min-w-0 leading-[1.3] font-semibold">{title}</span>
      </Link>
      {canPlay(item) && (
        <button
          type="button"
          aria-label={t("track.play", { title })}
          className={`absolute top-1/2 right-2.5 size-9 -translate-y-1/2 opacity-0 group-focus-within/tile:opacity-100 group-hover/tile:opacity-100 ${playFill}`}
          onClick={() => void playItem(item, title)}
        >
          <PlayIcon className="size-4" />
        </button>
      )}
    </div>
  );
}

export function Shortcuts({ name, items }: { name: string; items: Shortcut[] }) {
  return (
    <section aria-label={name} className="grid grid-cols-4 gap-3 max-[1199px]:grid-cols-3 max-[899px]:grid-cols-2">
      {items.map((item) => (
        <ShortcutTile key={item.type === "library" ? item.id : item.browseId} item={item} />
      ))}
    </section>
  );
}
