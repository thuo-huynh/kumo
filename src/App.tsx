import { MotionConfig } from "motion/react";
import { Tooltip } from "radix-ui";
import { useEffect } from "react";
import { useTranslation } from "react-i18next";
import { createHashRouter, NavLink, Outlet, useNavigate, type RouteObject } from "react-router";
import HomeIcon from "./assets/icons/home.svg?react";
import SearchIcon from "./assets/icons/search.svg?react";
import LibraryIcon from "./assets/icons/library.svg?react";
import SettingsIcon from "./assets/icons/settings.svg?react";
import BackIcon from "./assets/icons/chevron-left.svg?react";
import ForwardIcon from "./assets/icons/chevron-right.svg?react";
import markUrl from "../assets/brand/kumo-mark.svg";
import { AddToPlaylistDialog } from "./components/dialogs";
import { CommandPalette } from "./components/CommandPalette";
import { MiniPlayer, useMiniWindow } from "./components/MiniPlayer";
import { NowPlaying } from "./components/NowPlaying";
import { PlayerBar } from "./components/PlayerBar";
import { QueuePanel } from "./components/QueuePanel";
import { Skeleton } from "./components/PageState";
import { IconButton } from "./components/ui";
import { useAccentFromCover } from "./lib/accent";
import i18n from "./lib/i18n";
import { useShortcuts } from "./lib/useShortcuts";
import { usePlayer } from "./player/store";
import { toast, useUi } from "./stores/ui";

const navClass = ({ isActive }: { isActive: boolean }) =>
  `flex h-9 items-center gap-3 rounded-control px-3 text-[14px] transition-colors ${
    isActive ? "bg-overlay-selected text-fg-primary" : "text-fg-secondary hover:bg-overlay-hover hover:text-fg-primary"
  }`;

function Toaster() {
  const toasts = useUi((s) => s.toasts);
  return (
    <div aria-live="polite" className="pointer-events-none fixed right-5 bottom-28 z-50 flex flex-col gap-2">
      {toasts.map((toast) => (
        <div
          key={toast.id}
          className={`rounded-surface border border-hairline-default bg-bg-elevated px-4 py-2 text-[13px] ${
            toast.tone === "error" ? "text-status-error" : ""
          }`}
        >
          {toast.text}
        </div>
      ))}
    </div>
  );
}

export function Shell() {
  const { t } = useTranslation();
  const navigate = useNavigate();
  const queueOpen = useUi((s) => s.queueOpen);
  useAccentFromCover();
  const nowPlaying = useUi((s) => s.nowPlaying);
  const mini = useUi((s) => s.mini);
  useShortcuts();
  useMiniWindow();
  const playbackError = usePlayer((s) => (s.status === "error" ? s.error : null));
  useEffect(() => {
    // Not `t`: it changes with the language, which would repeat the toast.
    if (playbackError) toast(i18n.t(`error.${playbackError.code}`), "error");
  }, [playbackError]);
  return (
    <div className="relative flex h-full flex-col bg-bg-base">
      {mini && <MiniPlayer size={mini} />}
      {nowPlaying && !mini && <NowPlaying />}
      {/* Covered by Now Playing, so out of the tab order while it is open. */}
      <div className="flex min-h-0 flex-1" inert={nowPlaying || mini !== null}>
        <aside className="flex w-60 shrink-0 flex-col gap-6 border-r border-hairline-subtle bg-bg-raised px-4 pt-6">
          <div className="flex items-center gap-2.5">
            <img src={markUrl} alt="" className="h-9 w-9" />
            <div>
              <div className="font-display text-[22px] leading-none font-extrabold tracking-[-0.02em]">Kumo</div>
              <div className="mt-1 font-mono text-[9px] tracking-[0.14em] text-fg-tertiary uppercase">
                {t("app.tagline")}
              </div>
            </div>
          </div>
          <div className="flex gap-1">
            <IconButton label={t("nav.back")} onClick={() => navigate(-1)}>
              <BackIcon className="size-4" />
            </IconButton>
            <IconButton label={t("nav.forward")} onClick={() => navigate(1)}>
              <ForwardIcon className="size-4" />
            </IconButton>
          </div>
          <nav className="flex flex-col gap-1">
            <NavLink to="/" end className={navClass}>
              <HomeIcon className="size-[18px]" />
              {t("nav.home")}
            </NavLink>
            <NavLink to="/search" className={navClass}>
              <SearchIcon className="size-[18px]" />
              {t("nav.search")}
            </NavLink>
            <NavLink to="/library" className={navClass}>
              <LibraryIcon className="size-[18px]" />
              {t("nav.library")}
            </NavLink>
          </nav>
          <nav className="mt-auto mb-4 flex flex-col gap-1">
            <NavLink to="/settings" className={navClass}>
              <SettingsIcon className="size-[18px]" />
              {t("nav.settings")}
            </NavLink>
          </nav>
        </aside>
        <main data-scroll className="min-w-0 flex-1 overflow-y-auto px-12 pt-9 pb-8">
          <Outlet />
        </main>
        {queueOpen && <QueuePanel />}
      </div>
      <div inert={nowPlaying || mini !== null}>
        <PlayerBar />
      </div>
      <AddToPlaylistDialog />
      <CommandPalette />
      <Toaster />
    </div>
  );
}

export function Providers({ children }: { children: React.ReactNode }) {
  return (
    <MotionConfig reducedMotion="user">
      <Tooltip.Provider delayDuration={400}>{children}</Tooltip.Provider>
    </MotionConfig>
  );
}

const page = (load: () => Promise<{ default: React.ComponentType }>) => async () => ({
  Component: (await load()).default,
});

export const routes: RouteObject[] = [
  {
    path: "/",
    element: <Shell />,
    hydrateFallbackElement: <Skeleton />,
    children: [
      { index: true, lazy: page(() => import("./pages/Home")) },
      { path: "search", lazy: page(() => import("./pages/Search")) },
      { path: "album/:browseId", lazy: page(() => import("./pages/Album")) },
      { path: "artist/:channelId", lazy: page(() => import("./pages/Artist")) },
      { path: "playlist/:playlistId", lazy: page(() => import("./pages/CatalogPlaylist")) },
      { path: "library", lazy: page(() => import("./pages/Library")) },
      { path: "library/playlist/:id", lazy: page(() => import("./pages/LibraryPlaylist")) },
      { path: "liked", lazy: async () => ({ Component: (await import("./pages/LibraryPlaylist")).Liked }) },
      { path: "settings", lazy: page(() => import("./pages/Settings")) },
    ],
  },
];

export const createRouter = () => createHashRouter(routes);
