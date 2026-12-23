import { MotionConfig } from "motion/react";
import { Tooltip } from "radix-ui";
import { useEffect } from "react";
import { createHashRouter, Outlet, useLocation, type RouteObject } from "react-router";
import { CastBanner } from "./components/Cast";
import { AddToPlaylistDialog } from "./components/dialogs";
import { CommandPalette } from "./components/CommandPalette";
import { CreditsDialog } from "./components/CreditsDialog";
import { OfflineNotice } from "./components/Downloads";
import { PrivateBadge } from "./components/History";
import { MiniPlayer, useMiniWindow } from "./components/MiniPlayer";
import { NowPlaying } from "./components/NowPlaying";
import { PlayerBar } from "./components/PlayerBar";
import { QueuePanel } from "./components/QueuePanel";
import { RemoteBanner } from "./components/Remote";
import { Sidebar } from "./components/Sidebar";
import { SourceDialog } from "./components/SourceDialog";
import { TagEditor } from "./components/TagEditor";
import { Welcome } from "./components/Welcome";
import { Skeleton } from "./components/PageState";
import { useAccentFromCover } from "./lib/accent";
import "./lib/i18n";
import { currentTrack } from "./lib/queue";
import "./lib/i18nCast";
import "./lib/i18nContent";
import "./lib/i18nData";
import "./lib/i18nLocal";
import "./lib/i18nShows";
import { failureText, isStation, useAskOnAir } from "./lib/stations";
import "./lib/i18nDownloads";
import "./lib/i18nSound";
import "./lib/i18nPremium";
import "./lib/i18nSpotify";
import "./lib/i18nRadio";
import { usePasteLink } from "./lib/usePasteLink";
import { useShortcuts } from "./lib/useShortcuts";
import { useQueueStorage } from "./player/persist";
import { useSoundSettings } from "./player/sound";
import { usePlayer } from "./player/store";
import { toast, useUi } from "./stores/ui";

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
  const { pathname } = useLocation();
  const queueOpen = useUi((s) => s.queueOpen);
  useAccentFromCover();
  const nowPlaying = useUi((s) => s.nowPlaying);
  const mini = useUi((s) => s.mini);
  useShortcuts();
  usePasteLink();
  useMiniWindow();
  useQueueStorage();
  useSoundSettings();
  useAskOnAir(
    usePlayer((s) => {
      const id = currentTrack(s.queue)?.videoId;
      return s.status === "playing" && isStation(id) ? id! : null;
    }),
  );
  const playbackError = usePlayer((s) => (s.status === "error" ? s.error : null));
  useEffect(() => {
    if (playbackError) toast(failureText(playbackError, currentTrack(usePlayer.getState().queue)), "error");
  }, [playbackError]);
  return (
    <div className="relative flex h-full flex-col bg-bg-base">
      {mini && <MiniPlayer size={mini} />}
      {nowPlaying && !mini && <NowPlaying />}
      {/* Covered by Now Playing, so out of the tab order while it is open. */}
      <div className="flex min-h-0 flex-1" inert={nowPlaying || mini !== null}>
        <Sidebar />
        <main data-scroll className="min-w-0 flex-1 overflow-y-auto px-12 pt-9 pb-8">
          <div key={pathname} className="page-enter">
            <Outlet />
          </div>
        </main>
        {queueOpen && <QueuePanel />}
      </div>
      <div inert={nowPlaying || mini !== null}>
        <RemoteBanner />
        <CastBanner />
        <OfflineNotice />
        <PlayerBar />
      </div>
      <AddToPlaylistDialog />
      <SourceDialog />
      <CreditsDialog />
      <TagEditor />
      <CommandPalette />
      <Welcome />
      <PrivateBadge />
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
      { path: "stations", lazy: page(() => import("./pages/Stations")) },
      { path: "podcasts", lazy: page(() => import("./pages/Podcasts")) },
      { path: "audiobooks", lazy: page(() => import("./pages/Audiobooks")) },
      { path: "local", lazy: page(() => import("./pages/Local")) },
      { path: "library", lazy: page(() => import("./pages/Library")) },
      { path: "library/import", lazy: page(() => import("./pages/Import")) },
      { path: "library/playlist/:id", lazy: page(() => import("./pages/LibraryPlaylist")) },
      { path: "liked", lazy: async () => ({ Component: (await import("./pages/LibraryPlaylist")).Liked }) },
      { path: "settings", lazy: page(() => import("./pages/Settings")) },
      { path: "library/rules/:id", lazy: page(() => import("./pages/RulePlaylist")) },
      { path: "radio", lazy: page(() => import("./pages/Radio")) },
      { path: "smart-lists", lazy: page(() => import("./pages/SmartLists")) },
      { path: "smart-lists/:id", lazy: async () => ({ Component: (await import("./pages/SmartLists")).SmartList }) },
      { path: "stats", lazy: page(() => import("./pages/Stats")) },
      { path: "stats/year", lazy: page(() => import("./pages/Year")) },
    ],
  },
];

export const createRouter = () => createHashRouter(routes);
