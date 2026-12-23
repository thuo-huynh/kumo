import { useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { NavLink, useNavigate } from "react-router";
import HomeIcon from "../assets/icons/home.svg?react";
import SearchIcon from "../assets/icons/search.svg?react";
import LibraryIcon from "../assets/icons/library.svg?react";
import StationIcon from "../assets/icons/broadcast.svg?react";
import BookIcon from "../assets/icons/book.svg?react";
import PodcastIcon from "../assets/icons/podcast.svg?react";
import LocalIcon from "../assets/icons/folder.svg?react";
import SettingsIcon from "../assets/icons/settings.svg?react";
import SidebarIcon from "../assets/icons/sidebar.svg?react";
import BackIcon from "../assets/icons/chevron-left.svg?react";
import ForwardIcon from "../assets/icons/chevron-right.svg?react";
import HeartIcon from "../assets/icons/heart-filled.svg?react";
import PlaylistIcon from "../assets/icons/playlist.svg?react";
import StatsIcon from "../assets/icons/stats.svg?react";
import SmartListsIcon from "../assets/icons/sparkle.svg?react";
import RadioIcon from "../assets/icons/radio.svg?react";
import markUrl from "../../assets/brand/kumo-mark.svg";
import { api, type Playlist, type Track } from "../lib/api";
import { useTrackDrop } from "../lib/dnd";
import { useLibraryMutation, usePlaylists } from "../lib/queries";
import { updateSettings, useSettings } from "../stores/settings";
import { toast } from "../stores/ui";
import { IconButton } from "./ui";

export const SIDEBAR = { min: 180, max: 400, fallback: 240 };

const navClass = ({ isActive }: { isActive: boolean }) =>
  `flex h-9 shrink-0 items-center gap-3 rounded-control px-3 text-[14px] transition-colors ${
    isActive ? "bg-overlay-selected text-fg-primary" : "text-fg-secondary hover:bg-overlay-hover hover:text-fg-primary"
  }`;

/** A Library playlist, and a place to drop Tracks on. */
function PlaylistLink({ playlist, rail }: { playlist: Playlist; rail: boolean }) {
  const { t } = useTranslation();
  const name = playlist.isLiked ? t("library.liked") : playlist.name;
  const add = useLibraryMutation(
    async (track: Track) => {
      if (!playlist.isLiked) return api.addToPlaylist(playlist.id, track);
      const liked = await api.likedList();
      if (liked.some((x) => x.videoId === track.videoId)) return false;
      await api.toggleLiked(track);
      return true;
    },
    (added) => toast(t(added ? "library.added" : "library.exists", { name })),
  );
  const { over, drop } = useTrackDrop((track) => add.mutate(track));
  const Icon = playlist.isLiked ? HeartIcon : PlaylistIcon;
  return (
    <NavLink
      to={playlist.isLiked ? "/liked" : `/library/playlist/${playlist.id}`}
      aria-label={name}
      title={rail ? name : undefined}
      className={(state) => `${navClass(state)} ${over ? "outline-2 outline-accent" : ""}`}
      {...drop}
    >
      <Icon className="size-4 shrink-0" />
      {!rail && <span className="truncate">{name}</span>}
    </NavLink>
  );
}

export function Sidebar() {
  const { t } = useTranslation();
  const navigate = useNavigate();
  const rail = useSettings((s) => s.sidebarCollapsed);
  const saved = useSettings((s) => s.sidebarWidth) || SIDEBAR.fallback;
  const [dragged, setDragged] = useState<number | null>(null);
  const aside = useRef<HTMLElement>(null);
  const width = rail ? 64 : (dragged ?? saved);
  const playlists = usePlaylists().data ?? [];
  const links: [string, string, typeof HomeIcon][] = [
    ["/", "nav.home", HomeIcon],
    ["/search", "nav.search", SearchIcon],
    ["/library", "nav.library", LibraryIcon],
    ["/local", "local.title", LocalIcon],
    ["/stations", "stations.title", StationIcon],
    ["/podcasts", "shows.podcasts", PodcastIcon],
    ["/audiobooks", "shows.books", BookIcon],
    ["/smart-lists", "smartLists.title", SmartListsIcon],
    ["/radio", "radio.title", RadioIcon],
    ["/stats", "stats.title", StatsIcon],
  ];
  const clamp = (x: number) => Math.min(SIDEBAR.max, Math.max(SIDEBAR.min, x));
  const link = ([to, name, Icon]: (typeof links)[number]) => (
    <NavLink key={to} to={to} end={to === "/"} aria-label={t(name)} title={rail ? t(name) : undefined} className={navClass}>
      <Icon className="size-[18px] shrink-0" />
      {!rail && t(name)}
    </NavLink>
  );

  return (
    <aside
      ref={aside}
      style={{ width }}
      className={`relative flex shrink-0 flex-col gap-4 border-r border-hairline-subtle bg-bg-raised pt-6 ${rail ? "px-2" : "px-4"}`}
    >
      <div className="flex items-center gap-2.5">
        <img src={markUrl} alt="" className="h-9 w-9" />
        {!rail && (
          <div>
            <div className="font-display text-[22px] leading-none font-extrabold tracking-[-0.02em]">Kumo</div>
            <div className="mt-1 font-mono text-[9px] tracking-[0.14em] text-fg-tertiary uppercase">{t("app.tagline")}</div>
          </div>
        )}
      </div>
      <div className={`flex gap-1 ${rail ? "flex-col items-center" : ""}`}>
        <IconButton label={t("nav.back")} onClick={() => navigate(-1)}>
          <BackIcon className="size-4" />
        </IconButton>
        <IconButton label={t("nav.forward")} onClick={() => navigate(1)}>
          <ForwardIcon className="size-4" />
        </IconButton>
        <IconButton label={t(rail ? "nav.expand" : "nav.collapse")} onClick={() => void updateSettings({ sidebarCollapsed: !rail })}>
          <SidebarIcon className="size-4" />
        </IconButton>
      </div>
      <nav className="flex flex-col gap-1">{links.map(link)}</nav>
      <nav aria-label={t("tab.playlists")} className="flex min-h-0 flex-1 flex-col gap-1 overflow-y-auto">
        {playlists.map((p) => (
          <PlaylistLink key={p.id} playlist={p} rail={rail} />
        ))}
      </nav>
      <nav className="mb-4 flex flex-col gap-1">{link(["/settings", "nav.settings", SettingsIcon])}</nav>
      {!rail && (
        <div
          role="separator"
          aria-orientation="vertical"
          aria-label={t("nav.resize")}
          aria-valuenow={width}
          tabIndex={0}
          className="absolute inset-y-0 -right-1 w-2 cursor-col-resize"
          onPointerDown={(e) => e.currentTarget.setPointerCapture(e.pointerId)}
          onPointerMove={(e) => {
            if (e.currentTarget.hasPointerCapture(e.pointerId))
              setDragged(clamp(e.clientX - (aside.current?.getBoundingClientRect().left ?? 0)));
          }}
          onPointerUp={() => {
            if (dragged !== null) void updateSettings({ sidebarWidth: Math.round(dragged) });
            setDragged(null);
          }}
          onKeyDown={(e) => {
            const step = e.key === "ArrowLeft" ? -16 : e.key === "ArrowRight" ? 16 : 0;
            if (step) void updateSettings({ sidebarWidth: clamp(width + step) });
          }}
        />
      )}
    </aside>
  );
}
