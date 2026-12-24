import { Tabs } from "radix-ui";
import { useEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { Link } from "react-router";
import ChevronIcon from "../assets/icons/chevron-down.svg?react";
import CloseIcon from "../assets/icons/close.svg?react";
import VisualizerIcon from "../assets/icons/visualizer.svg?react";
import type { Track } from "../lib/api";
import { isMusic } from "../lib/origin";
import { useLiked } from "../lib/queries";
import { useCoverWash } from "../lib/useCoverColor";
import { useNowTrack } from "../lib/useNowTrack";
import { canWatch, useVideo } from "../lib/video";
import { useSettings } from "../stores/settings";
import { useUi } from "../stores/ui";
import { CastButton } from "./Cast";
import { Cover } from "./Cover";
import { CoverField } from "./CoverField";
import { LyricsPanel } from "./Lyrics";
import { PlayPause, Progress, Transport } from "./PlayerBar";
import { AutoplaySwitch, QueueActions, QueueList, QueueTabs } from "./QueueList";
import { SpokenPanel, useSpokenTabs, type SpokenTab } from "./Spoken";
import { LikeButton } from "./TrackList";
import { TrackMenu } from "./TrackMenu";
import { IconButton, tabItem } from "./ui";
import { AudioOnly, Watch } from "./Video";
import { Visualizer } from "./Visualizer";

/** The cover, and beside it what the tabs show; the tabs stand over the second column. */
const columns =
  "mx-auto grid w-full max-w-[1560px] grid-cols-[minmax(0,5fr)_minmax(0,7fr)] gap-x-[clamp(32px,6vw,84px)] px-[clamp(28px,7vw,108px)]";

const close = () => useUi.setState({ nowPlaying: false });

function choose(tab: string, track: Track) {
  if (tab === "video") return useVideo.setState({ on: true, askedFor: track.videoId });
  useVideo.setState({ on: false });
  useUi.setState({ nowTab: tab as "lyrics" | "queue" | SpokenTab });
}

function Names({ track, large }: { track: Track; large?: boolean }) {
  return (
    <div key={track.videoId} className="arrive min-w-0 flex-1">
      <h2 className={`truncate pb-1 font-display leading-tight font-extrabold tracking-[-0.03em] ${large ? "text-[clamp(22px,2.2vw,32px)]" : "text-[19px]"}`}>
        {track.title}
      </h2>
      <p className="truncate text-[15px] text-fg-secondary">
        {track.artistId ? (
          <Link to={`/artist/${track.artistId}`} className="hover:underline" onClick={close}>
            {track.artists.join(", ")}
          </Link>
        ) : (
          track.artists.join(", ")
        )}
      </p>
    </div>
  );
}

/** Covers the Shell, and lies behind the title bar so that both are one colour. The cover's colours are a small canvas, not a blur (ADR-0004). */
export function NowPlaying() {
  const { t } = useTranslation();
  const track = useNowTrack();
  const liked = useLiked().data?.some((x) => x.videoId === track?.videoId) ?? false;
  const wash = useCoverWash(track?.thumbnailUrl);
  const glow = useSettings((s) => s.glow);
  const asked = useUi((s) => s.nowTab);
  const watching = useVideo((s) => s.on);
  const [karaoke, setKaraoke] = useState(false);
  const [visualizer, setVisualizer] = useState(false);
  const panel = useRef<HTMLDivElement>(null);

  useEffect(() => {
    const before = document.activeElement as HTMLElement | null;
    panel.current?.focus();
    return () => before?.focus();
  }, []);

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      // An open menu or dialog takes its own Escape first.
      if (e.key !== "Escape" || e.defaultPrevented) return;
      if (karaoke) setKaraoke(false);
      else close();
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [karaoke]);

  const spoken = useSpokenTabs(track?.videoId);
  const music = !!track && isMusic(track.videoId);
  const tabs = [
    ...(music ? [["lyrics", t("lyrics.title")] as const] : spoken.map((name) => [name, t(`shows.${name}`)] as const)),
    ["queue", t("player.queue")] as const,
    ...(track && canWatch(track) ? [["video", t("video.title")] as const] : []),
  ];
  const wanted = watching ? "video" : asked;
  const tab = tabs.some(([name]) => name === wanted) ? wanted : tabs[0][0];
  const cover = track && <Cover url={track.thumbnailUrl} size={490} fluid alt={track.album?.title ?? track.title} />;

  return (
    <Tabs.Root value={tab} onValueChange={(next) => track && choose(next, track)} asChild>
      <div
        ref={panel}
        role="dialog"
        aria-label={t("nowPlaying.title")}
        tabIndex={-1}
        className="absolute inset-x-0 -top-[50px] bottom-0 isolate z-30 flex flex-col bg-bg-base pt-[50px] outline-none"
        style={{
          backgroundImage: wash
            ? `radial-gradient(75% 85% at 4% 0%, ${wash}, transparent), radial-gradient(60% 70% at 100% 100%, ${wash}, transparent)`
            : "radial-gradient(75% 85% at 4% 0%, var(--k-glow-1), transparent)",
        }}
      >
        {track?.thumbnailUrl && glow !== "off" && <CoverField url={track.thumbnailUrl} />}
        {karaoke && track && music ? (
          <>
            <header className="flex items-center gap-3.5 px-7 py-4">
              <Cover url={track.thumbnailUrl} size={56} alt="" />
              <div className="min-w-0 flex-1">
                <p className="truncate text-[15px] font-semibold">{track.title}</p>
                <p className="truncate text-[13px] text-fg-secondary">{track.artists.join(", ")}</p>
              </div>
              <IconButton label={t("lyrics.leaveKaraoke")} onClick={() => setKaraoke(false)}>
                <CloseIcon className="size-5" />
              </IconButton>
            </header>
            <LyricsPanel key={track.videoId} track={track} karaoke />
            <footer className="flex items-center gap-7 px-10 pt-4 pb-9">
              <PlayPause />
              <Progress />
            </footer>
          </>
        ) : (
          <>
            <header className="relative flex h-16 shrink-0 items-center">
              <IconButton label={t("nowPlaying.close")} className="absolute left-6 z-10" onClick={close}>
                <ChevronIcon className="size-5" />
              </IconButton>
              <div className={columns}>
                <Tabs.List aria-label={t("nowPlaying.tabs")} className="col-start-2 flex gap-[clamp(18px,2.1vw,30px)]">
                  {tabs.map(([name, text]) => (
                    <Tabs.Trigger key={name} value={name} className={`-outline-offset-2 ${tabItem}`}>
                      {text}
                    </Tabs.Trigger>
                  ))}
                </Tabs.List>
              </div>
              <div className="absolute right-6 flex">
                {track && (
                  <IconButton label={t("visualizer.title")} onClick={() => setVisualizer(true)}>
                    <VisualizerIcon className="size-[18px]" />
                  </IconButton>
                )}
                <CastButton />
              </div>
            </header>

            {tab === "video" && track ? (
              <Tabs.Content value="video" className="flex min-h-0 flex-1 flex-col items-center gap-5 px-10 pb-7 outline-none">
                <div className="flex min-h-0 w-full flex-1 flex-col items-center justify-center gap-4 overflow-y-auto">
                  <Watch
                    track={track}
                    className="min-h-0 w-full flex-1 object-contain"
                    cover={<div className="w-[min(320px,36vh)] shrink-0">{cover}</div>}
                  />
                </div>
                <div className="grid w-full max-w-[1100px] grid-cols-[minmax(0,1fr)_auto_minmax(0,1fr)] items-center gap-5">
                  <Names track={track} />
                  <Transport />
                  <div className="flex justify-end">
                    <AudioOnly track={track} />
                  </div>
                </div>
                <div className="w-full max-w-[1100px]">
                  <Progress />
                </div>
              </Tabs.Content>
            ) : (
              <div className={`min-h-0 flex-1 pb-9 ${columns}`}>
                <div className="flex min-h-0 flex-col justify-center gap-4">
                  <div className="w-full max-w-[max(150px,calc(100vh-400px))] self-start [@media(max-height:499px)]:hidden shadow-[0_24px_60px_rgba(0,0,0,.35)]">{cover}</div>
                  <div className="flex items-center gap-1">
                    {track ? <Names track={track} large /> : <p className="font-display text-[24px] font-extrabold">{t("player.empty")}</p>}
                    {track && music && <LikeButton track={track} liked={liked} />}
                    {track && <TrackMenu track={track} />}
                  </div>
                  <Progress />
                  <div className="flex justify-center max-[819px]:[&_button]:!size-10 max-[819px]:[&>div]:gap-0.5">
                    <Transport size="large" />
                  </div>
                </div>
                <Tabs.Content value={tab} className="flex min-h-0 min-w-0 flex-col outline-none">
                  {tab === "queue" ? (
                    <div className="flex min-h-0 w-full max-w-2xl flex-1 flex-col pt-3">
                      <div className="flex items-start justify-between gap-3">
                        <QueueTabs />
                        <QueueActions />
                      </div>
                      <div data-scroll className="mt-3 min-h-0 flex-1 overflow-y-auto px-2.5">
                        <QueueList />
                      </div>
                      <AutoplaySwitch />
                    </div>
                  ) : track && spoken.length > 0 ? (
                    <SpokenPanel key={track.videoId} track={track} tab={tab as SpokenTab} />
                  ) : (
                    track && music && <LyricsPanel key={track.videoId} track={track} onKaraoke={setKaraoke} />
                  )}
                </Tabs.Content>
              </div>
            )}
          </>
        )}
        {visualizer && <Visualizer onClose={() => setVisualizer(false)} />}
      </div>
    </Tabs.Root>
  );
}
