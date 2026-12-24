import { useEffect, useRef, useState, type FunctionComponent, type ReactNode, type SVGProps } from "react";
import { useTranslation } from "react-i18next";
import { NavLink, useLocation, useNavigate } from "react-router";
import BookIcon from "../assets/icons/book.svg?react";
import StationIcon from "../assets/icons/broadcast.svg?react";
import DownIcon from "../assets/icons/chevron-down.svg?react";
import UpIcon from "../assets/icons/chevron-up.svg?react";
import HeartIcon from "../assets/icons/heart-filled.svg?react";
import HomeIcon from "../assets/icons/home.svg?react";
import LibraryIcon from "../assets/icons/library.svg?react";
import PlaylistIcon from "../assets/icons/playlist.svg?react";
import PlusIcon from "../assets/icons/plus.svg?react";
import PodcastIcon from "../assets/icons/podcast.svg?react";
import RadioIcon from "../assets/icons/radio.svg?react";
import SearchIcon from "../assets/icons/search.svg?react";
import SettingsIcon from "../assets/icons/settings.svg?react";
import SidebarIcon from "../assets/icons/sidebar.svg?react";
import SmartListsIcon from "../assets/icons/sparkle.svg?react";
import StatsIcon from "../assets/icons/stats.svg?react";
import { api, type Playlist } from "../lib/api";
import { useTrackDrop } from "../lib/dnd";
import { useAddToPlaylist } from "../lib/libraryActions";
import { useLibraryMutation, usePlaylists } from "../lib/queries";
import { updateSettings, useSettings } from "../stores/settings";
import { NameDialog } from "./dialogs";
import { caps, IconButton, Tip } from "./ui";

export const SIDEBAR = { min: 200, max: 400, fallback: 240 };
/** Icons only. */
const RAIL = 72;

/** The Tip of an icon in the rail. Around a box, not the NavLink itself: a Tip joins class names as text, and a NavLink's is a function. */
function RailTip({ label, children }: { label: string; children: ReactNode }) {
  return (
    <Tip label={label}>
      <div>{children}</div>
    </Tip>
  );
}

type Place = [to: string, name: string, Icon: FunctionComponent<SVGProps<SVGSVGElement>>];

const MAIN: Place[] = [
  ["/", "nav.home", HomeIcon],
  ["/search", "nav.search", SearchIcon],
  ["/library", "nav.library", LibraryIcon],
];
const MORE: Place[] = [
  ["/smart-lists", "smartLists.title", SmartListsIcon],
  ["/radio", "radio.title", RadioIcon],
  ["/podcasts", "shows.podcasts", PodcastIcon],
  ["/audiobooks", "shows.books", BookIcon],
  ["/stations", "stations.title", StationIcon],
  ["/stats", "stats.title", StatsIcon],
];
/** Pages that are reached from another one, and light its place up. */
const PARENTS: Record<string, string> = { "/home": "/", "/history": "/stats", "/blend": "/stats" };
const placeOf = (pathname: string) => PARENTS[pathname] ?? pathname;
const SETTINGS: Place = ["/settings", "nav.settings", SettingsIcon];

function PlaceLink({ place: [to, name, Icon], rail }: { place: Place; rail: boolean }) {
  const { t } = useTranslation();
  const parent = PARENTS[useLocation().pathname] === to;
  const link = (
    <NavLink
      to={to}
      end={to === "/"}
      aria-label={t(name)}
      className={({ isActive }) =>
        `flex h-9 shrink-0 items-center gap-4 rounded-full text-[14px] font-semibold ${rail ? "justify-center" : "px-4"} ${
          isActive || parent ? "bg-overlay-selected [&>svg]:text-accent" : "text-fg-secondary hover:bg-overlay-hover hover:text-fg-primary"
        }`
      }
    >
      <Icon aria-hidden className="size-5 shrink-0" />
      {!rail && <span className="truncate">{t(name)}</span>}
    </NavLink>
  );
  return rail ? <RailTip label={t(name)}>{link}</RailTip> : link;
}

/** A Library playlist, and a place to drop Tracks on. */
function PlaylistLink({ playlist, rail }: { playlist: Playlist; rail: boolean }) {
  const { t } = useTranslation();
  const name = playlist.isLiked ? t("library.liked") : playlist.name;
  const add = useAddToPlaylist();
  const { over, drop } = useTrackDrop((track) => add.mutate({ playlist, track }));
  const Icon = playlist.isLiked ? HeartIcon : PlaylistIcon;
  const link = (
    <NavLink
      to={playlist.isLiked ? "/liked" : `/library/playlist/${playlist.id}`}
      aria-label={name}
      className={({ isActive }) =>
        `flex shrink-0 items-center gap-3 rounded-full ${rail ? "h-9 justify-center" : "h-[31px] px-4"} ${
          isActive ? "bg-overlay-selected font-semibold" : "font-medium text-fg-secondary hover:bg-overlay-hover hover:text-fg-primary"
        } ${over ? "outline-2 -outline-offset-2 outline-accent" : ""}`
      }
      {...drop}
    >
      {rail ? (
        <Icon aria-hidden className="size-5" />
      ) : (
        <>
          <span className="min-w-0 flex-1 truncate">{name}</span>
          <span className="font-mono text-[11px]">{playlist.trackCount}</span>
        </>
      )}
    </NavLink>
  );
  return rail ? <RailTip label={name}>{link}</RailTip> : link;
}

const MORE_KEY = "kumo-sidebar-more";

/** Open when the user left it so, and whenever the page showing is in it. */
function useMore() {
  const { pathname } = useLocation();
  const [open, setOpen] = useState(() => localStorage.getItem(MORE_KEY) === "1");
  const inside = MORE.some(([to]) => placeOf(pathname) === to || pathname.startsWith(`${to}/`));
  useEffect(() => {
    if (inside) setOpen(true);
  }, [inside]);
  const toggle = () => {
    localStorage.setItem(MORE_KEY, open ? "0" : "1");
    setOpen(!open);
  };
  return [open, toggle] as const;
}

export function Sidebar() {
  const { t } = useTranslation();
  const navigate = useNavigate();
  const rail = useSettings((s) => s.sidebarCollapsed);
  const saved = useSettings((s) => s.sidebarWidth) || SIDEBAR.fallback;
  const [dragged, setDragged] = useState<number | null>(null);
  const [more, toggleMore] = useMore();
  const [creating, setCreating] = useState(false);
  const aside = useRef<HTMLElement>(null);
  const clamp = (x: number) => Math.min(SIDEBAR.max, Math.max(SIDEBAR.min, x));
  const width = rail ? RAIL : (dragged ?? clamp(saved));
  const playlists = usePlaylists().data ?? [];
  const create = useLibraryMutation(api.createPlaylist, (made) => void navigate(`/library/playlist/${made.id}`));
  const Chevron = more ? UpIcon : DownIcon;
  const railButton = "!h-9 !w-full";
  const moreButton = (
    <button
      type="button"
      aria-expanded={more}
      aria-label={t("sidebar.more")}
      className={`flex shrink-0 items-center gap-2 rounded-full hover:bg-overlay-hover ${rail ? "h-9 w-full justify-center" : "h-[31px] px-4"}`}
      onClick={toggleMore}
    >
      {!rail && <span className={caps}>{t("sidebar.more")}</span>}
      <Chevron aria-hidden className={`text-fg-secondary ${rail ? "size-5" : "size-3.5"}`} />
    </button>
  );

  return (
    <aside ref={aside} style={{ width }} className="relative flex shrink-0 flex-col border-r border-hairline-subtle px-3.5 pt-4 pb-3.5">
      {/* In the rail, room for the scrollbar on both sides keeps the icons in the middle. */}
      <div
        className={`flex min-h-0 flex-1 flex-col gap-0.5 overflow-y-auto px-1 pb-2 ${rail ? "-mx-3.5 [scrollbar-gutter:stable_both-edges]" : "-mx-1"}`}
      >
        <nav aria-label={t("sidebar.main")} className="flex flex-col gap-0.5">
          {MAIN.map((place) => (
            <PlaceLink key={place[0]} place={place} rail={rail} />
          ))}
          {rail ? <RailTip label={t("sidebar.more")}>{moreButton}</RailTip> : moreButton}
          {more && MORE.map((place) => <PlaceLink key={place[0]} place={place} rail={rail} />)}
        </nav>
        <div className={`flex items-center ${rail ? "" : "justify-between pt-1 pl-4"}`}>
          {!rail && <span className={caps}>{t("sidebar.playlists")}</span>}
          <IconButton label={t("library.newPlaylist")} className={rail ? railButton : "!size-9"} onClick={() => setCreating(true)}>
            <PlusIcon className={rail ? "size-5" : "size-[18px]"} />
          </IconButton>
        </div>
        <nav aria-label={t("tab.playlists")} className="flex flex-col gap-0.5">
          {playlists.map((p) => (
            <PlaylistLink key={p.id} playlist={p} rail={rail} />
          ))}
        </nav>
      </div>
      <div className={`flex items-center pt-1 ${rail ? "flex-col gap-0.5" : "gap-1"}`}>
        <nav aria-label={t("nav.settings")} className={rail ? "w-full" : "min-w-0 flex-1"}>
          <PlaceLink place={SETTINGS} rail={rail} />
        </nav>
        <IconButton
          label={t(rail ? "nav.expand" : "nav.collapse")}
          className={rail ? railButton : ""}
          onClick={() => void updateSettings({ sidebarCollapsed: !rail })}
        >
          <SidebarIcon className={rail ? "size-5" : "size-[18px]"} />
        </IconButton>
      </div>
      <NameDialog
        open={creating}
        onClose={() => setCreating(false)}
        title={t("library.newPlaylist")}
        submitLabel={t("library.create")}
        onSubmit={(name) => create.mutate(name)}
      />
      {!rail && (
        <div
          role="separator"
          aria-orientation="vertical"
          aria-label={t("nav.resize")}
          aria-valuenow={width}
          aria-valuemin={SIDEBAR.min}
          aria-valuemax={SIDEBAR.max}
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
