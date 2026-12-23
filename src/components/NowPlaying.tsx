import { useEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import CloseIcon from "../assets/icons/close.svg?react";
import LyricsIcon from "../assets/icons/lyrics.svg?react";
import VisualizerIcon from "../assets/icons/visualizer.svg?react";
import { isMusic } from "../lib/origin";
import { isSpoken } from "../lib/shows";
import { useNowTrack } from "../lib/useNowTrack";
import { useUi } from "../stores/ui";
import { LyricsPanel } from "./Lyrics";
import { Progress, Transport } from "./PlayerBar";
import { SpokenPanel } from "./Spoken";
import { IconButton } from "./ui";
import { VideoButton, Watch } from "./Video";
import { Visualizer } from "./Visualizer";

const close = () => useUi.setState({ nowPlaying: false });

/** Covers the Shell below the title bar. A gradient, not a blur (ADR-0004). */
export function NowPlaying() {
  const { t } = useTranslation();
  const track = useNowTrack();
  const [showLyrics, setShowLyrics] = useState(true);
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

  return (
    <div
      ref={panel}
      role="dialog"
      aria-label={t("nowPlaying.title")}
      tabIndex={-1}
      className="absolute inset-0 z-30 flex flex-col bg-bg-base outline-none"
      style={{
        backgroundImage:
          "radial-gradient(120% 90% at 20% 10%, color-mix(in srgb, var(--k-accent-base) 28%, transparent), transparent 70%)",
      }}
    >
      <div className="flex justify-end gap-1 p-3">
        {track && (
          <IconButton label={t("lyrics.title")} active={showLyrics} onClick={() => setShowLyrics(!showLyrics)}>
            <LyricsIcon className="size-4" />
          </IconButton>
        )}
        {track && <VideoButton track={track} />}
        {track && (
          <IconButton label={t("visualizer.title")} onClick={() => setVisualizer(true)}>
            <VisualizerIcon className="size-4" />
          </IconButton>
        )}
        <IconButton label={t("nowPlaying.close")} onClick={close}>
          <CloseIcon className="size-4" />
        </IconButton>
      </div>

      <div className="flex min-h-0 flex-1 items-stretch justify-center gap-12 px-12">
        {!karaoke && (
          <div className="flex min-w-0 flex-col items-center justify-center gap-5">
            {track && <Watch track={track} size={360} />}
            <div className="max-w-[360px] text-center">
              <h2 className="font-display truncate text-[28px] font-extrabold">{track?.title ?? t("player.empty")}</h2>
              <p className="truncate text-fg-secondary">{track?.artists.join(", ")}</p>
            </div>
          </div>
        )}
        {track && showLyrics && isSpoken(track.videoId) && <SpokenPanel key={track.videoId} track={track} />}
        {track && (showLyrics || karaoke) && isMusic(track.videoId) && (
          <LyricsPanel key={track.videoId} track={track} karaoke={karaoke} onKaraoke={setKaraoke} />
        )}
      </div>

      <div className="mx-auto flex w-full max-w-2xl flex-col items-center gap-2 px-6 pt-3 pb-6">
        <Transport />
        <Progress />
      </div>
      {visualizer && <Visualizer onClose={() => setVisualizer(false)} />}
    </div>
  );
}
