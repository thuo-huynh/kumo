/** What Home opens with besides its shelves: what is playing, and the way into the Library. */
import { useQueryClient } from "@tanstack/react-query";
import { useTranslation } from "react-i18next";
import { Link } from "react-router";
import PauseIcon from "../assets/icons/pause.svg?react";
import PlayIcon from "../assets/icons/play.svg?react";
import { api, type Track } from "../lib/api";
import { isYoutube } from "../lib/origin";
import { catalogKeys } from "../lib/queries";
import { useCoverWash } from "../lib/useCoverColor";
import type { Shortcut } from "../lib/useHome";
import { usePlayer } from "../player/store";
import { toast, useUi } from "../stores/ui";
import { describe } from "./Card";
import { Cover } from "./Cover";
import { PlaylistArt } from "./PlaylistArt";
import { caps, Tip } from "./ui";

export function partOfDay(hour: number): "morning" | "afternoon" | "evening" | "night" {
  if (hour >= 5 && hour < 12) return "morning";
  if (hour >= 12 && hour < 17) return "afternoon";
  return hour >= 17 && hour < 22 ? "evening" : "night";
}

const fill = "flex shrink-0 items-center justify-center rounded-full bg-accent text-accent-on transition-transform hover:bg-accent-hover active:scale-[.96]";

/** The Track playing, or the one the Queue stopped at, on its cover's colour. */
export function NowHero({ track }: { track: Track }) {
  const { t } = useTranslation();
  const playing = usePlayer((s) => s.status === "playing" || s.status === "loading");
  const wash = useCoverWash(track.thumbnailUrl);
  const label = t(playing ? "player.pause" : "player.play");
  return (
    <section
      aria-label={t(playing ? "homePage.now" : "homePage.next")}
      className="flex min-h-[184px] items-center gap-7 overflow-hidden rounded-panel border border-hairline-subtle bg-bg-raised p-5"
      style={wash ? { backgroundImage: `linear-gradient(100deg, ${wash}, transparent 78%)` } : undefined}
    >
      <button
        type="button"
        aria-label={t("nowPlaying.open")}
        className="shrink-0 rounded-surface shadow-[0_12px_32px_rgba(0,0,0,.3)] hover:opacity-90"
        onClick={() => useUi.setState({ nowPlaying: true })}
      >
        <Cover url={track.thumbnailUrl} size={144} alt="" />
      </button>
      <div key={track.videoId} className="arrive min-w-0 flex-1">
        <p className={caps}>{t(playing ? "homePage.now" : "homePage.next")}</p>
        <h2 className="mt-2 truncate pb-1 font-display text-[clamp(26px,3vw,40px)] leading-tight font-extrabold tracking-[-0.035em]">{track.title}</h2>
        <p className="truncate text-fg-secondary">{track.artists.join(", ")}</p>
      </div>
      <Tip label={label}>
        <button type="button" aria-label={label} className={`mr-2 size-14 ${fill}`} onClick={() => usePlayer.getState().toggle()}>
          {playing ? <PauseIcon className="size-6" /> : <PlayIcon className="size-6" />}
        </button>
      </Tip>
    </section>
  );
}

function ShortcutTile({ item }: { item: Shortcut }) {
  const { t } = useTranslation();
  const client = useQueryClient();
  const { title, to } = describe(item, t);
  const play = async () => {
    try {
      const page =
        item.type === "library"
          ? await client.fetchQuery({ queryKey: ["library", "playlist", item.id], queryFn: () => api.playlist(item.id) })
          : await client.fetchQuery({ queryKey: ["catalog", catalogKeys.album(item.browseId)], queryFn: () => api.album(item.browseId) });
      if (page.tracks.length) usePlayer.getState().playQueue(page.tracks, 0);
    } catch {
      toast(t("homePage.unplayable", { name: title }));
    }
  };
  return (
    <div className="group/tile relative">
      <Link
        to={to}
        className="flex h-[60px] items-center gap-3.5 overflow-hidden rounded-surface border border-hairline-default bg-bg-raised pr-4 transition-colors group-hover/tile:border-hairline-control group-hover/tile:bg-overlay-hover"
      >
        <span className="-ml-px shrink-0">
          {item.type === "library" ? <PlaylistArt playlist={item} size={60} /> : <Cover url={item.thumbnailUrl ?? undefined} size={60} alt="" />}
        </span>
        <span className="line-clamp-2 min-w-0 leading-[1.3] font-semibold">{title}</span>
      </Link>
      {(item.type === "library" || isYoutube(item.browseId)) && (
        <button
          type="button"
          aria-label={t("track.play", { title })}
          className={`absolute top-1/2 right-2.5 size-9 -translate-y-1/2 opacity-0 group-focus-within/tile:opacity-100 group-hover/tile:opacity-100 ${fill}`}
          onClick={() => void play()}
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
