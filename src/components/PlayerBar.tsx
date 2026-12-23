import { Slider } from "radix-ui";
import { useState } from "react";
import { useTranslation } from "react-i18next";
import { useLiked } from "../lib/queries";
import { usePlayer, useProgress } from "../player/store";
import { useUi } from "../stores/ui";
import PlayIcon from "../assets/icons/play.svg?react";
import PauseIcon from "../assets/icons/pause.svg?react";
import NextIcon from "../assets/icons/next.svg?react";
import PrevIcon from "../assets/icons/prev.svg?react";
import ShuffleIcon from "../assets/icons/shuffle.svg?react";
import RepeatIcon from "../assets/icons/repeat.svg?react";
import RepeatOneIcon from "../assets/icons/repeat-one.svg?react";
import VolumeIcon from "../assets/icons/volume-2.svg?react";
import MuteIcon from "../assets/icons/mute.svg?react";
import QueueIcon from "../assets/icons/queue.svg?react";
import { CodecBadge } from "./CodecBadge";
import { CastButton } from "./Cast";
import { Cover } from "./Cover";
import { isMusic } from "../lib/origin";
import { failureText, isStation } from "../lib/stations";
import { useNowTrack } from "../lib/useNowTrack";
import { formatTime, LikeButton } from "./TrackList";
import { IconButton, secondaryButton, Tip } from "./ui";

function Bar({
  label,
  value,
  max,
  disabled,
  onChange,
  onCommit,
  className,
}: {
  label: string;
  value: number;
  max: number;
  disabled?: boolean;
  onChange: (v: number) => void;
  onCommit?: (v: number) => void;
  className: string;
}) {
  return (
    <Slider.Root
      value={[value]}
      max={max}
      step={max / 200}
      disabled={disabled}
      onValueChange={([v]) => onChange(v)}
      onValueCommit={([v]) => onCommit?.(v)}
      className={`relative flex h-4 touch-none items-center ${className}`}
    >
      <Slider.Track className="relative h-1 grow rounded-full bg-overlay-pressed">
        <Slider.Range className="absolute h-full rounded-full bg-accent" />
      </Slider.Track>
      <Slider.Thumb aria-label={label} className="block size-3 rounded-full bg-fg-primary" />
    </Slider.Root>
  );
}

/** The only part that re-renders every second. */
export function Progress() {
  const { t } = useTranslation();
  // Whole seconds: each redraw costs a full frame, and the engine ticks four times a second.
  const positionSec = useProgress((s) => Math.floor(s.positionSec));
  const durationSec = useProgress((s) => s.durationSec);
  const [drag, setDrag] = useState<number | null>(null);
  const shown = drag ?? positionSec;
  const live = useNowTrack();
  // Without an end there is nothing to move along.
  if (isStation(live?.videoId)) {
    return (
      <div className="flex h-4 w-full items-center justify-center font-mono text-[11px] text-accent">
        {t("stations.live")}
      </div>
    );
  }
  return (
    <div className="flex w-full items-center gap-2 font-mono text-[11px] text-fg-tertiary">
      <span className="w-10 text-right">{formatTime(shown)}</span>
      <Bar
        label={t("player.seek")}
        value={shown}
        max={durationSec || 1}
        disabled={!durationSec}
        onChange={setDrag}
        onCommit={(v) => {
          usePlayer.getState().seek(v);
          setDrag(null);
        }}
        className="flex-1"
      />
      <span className="w-10">{formatTime(durationSec)}</span>
    </div>
  );
}

export function Transport() {
  const { t } = useTranslation();
  const track = useNowTrack();
  const status = usePlayer((s) => s.status);
  const shuffle = usePlayer((s) => s.queue.shuffle);
  const repeat = usePlayer((s) => s.queue.repeat);
  const player = usePlayer.getState();
  const playing = status === "playing" || status === "loading";
  const Repeat = repeat === "one" ? RepeatOneIcon : RepeatIcon;
  return (
    <div className="flex items-center gap-2">
      <IconButton label={t("player.shuffle")} active={shuffle} onClick={player.toggleShuffle}>
        <ShuffleIcon className="size-4" />
      </IconButton>
      <IconButton label={t("player.previous")} disabled={!track} onClick={player.previous}>
        <PrevIcon className="size-4" />
      </IconButton>
      <Tip label={t(playing ? "player.pause" : "player.play")}>
        <button
          type="button"
          aria-label={t(playing ? "player.pause" : "player.play")}
          className="flex size-10 items-center justify-center rounded-control bg-accent text-accent-on hover:bg-accent-hover active:bg-accent-pressed disabled:opacity-40"
          disabled={!track}
          onClick={player.toggle}
        >
          {playing ? <PauseIcon className="size-4" /> : <PlayIcon className="size-4" />}
        </button>
      </Tip>
      <IconButton label={t("player.next")} disabled={!track} onClick={player.next}>
        <NextIcon className="size-4" />
      </IconButton>
      <IconButton
        label={t(repeat === "off" ? "player.repeatOff" : repeat === "all" ? "player.repeatAll" : "player.repeatOne")}
        active={repeat !== "off"}
        onClick={player.cycleRepeat}
      >
        <Repeat className="size-4" />
      </IconButton>
    </div>
  );
}

export function PlayerBar() {
  const { t } = useTranslation();
  const track = useNowTrack();
  const status = usePlayer((s) => s.status);
  const error = usePlayer((s) => s.error);
  const volume = usePlayer((s) => s.volume);
  const muted = usePlayer((s) => s.muted);
  const queueOpen = useUi((s) => s.queueOpen);
  const liked = useLiked().data?.some((x) => x.videoId === track?.videoId) ?? false;
  const player = usePlayer.getState();

  return (
    <footer className="flex h-[88px] shrink-0 items-center gap-4 border-t border-hairline-subtle bg-bg-raised px-5">
      <div className="flex min-w-0 flex-1 items-center gap-3">
        {track ? (
          <button
            type="button"
            aria-label={t("nowPlaying.open")}
            className="shrink-0 rounded-surface"
            onClick={() => useUi.setState({ nowPlaying: true })}
          >
            <Cover url={track.thumbnailUrl} size={56} alt={track.album?.title ?? track.title} />
          </button>
        ) : (
          <div className="size-14 rounded-surface bg-bg-overlay" />
        )}
        <div className="min-w-0">
          <div className="truncate font-semibold">{track?.title ?? t("player.empty")}</div>
          {status === "error" && error ? (
            <div role="alert" className="truncate text-[13px] text-status-error">
              {failureText(error, track)}
            </div>
          ) : (
            <div className="truncate text-[13px] text-fg-tertiary">
              {status === "loading" ? t("player.loading") : track?.artists.join(", ") || "—"}
            </div>
          )}
        </div>
        {track && isMusic(track.videoId) && <LikeButton track={track} liked={liked} />}
        {status === "error" && (
          <button type="button" className={secondaryButton} onClick={player.retry}>
            {t("player.retry")}
          </button>
        )}
      </div>

      <div className="flex w-[40%] max-w-xl flex-col items-center gap-1">
        <Transport />
        <Progress />
      </div>

      <div className="flex flex-1 items-center justify-end gap-2">
        <CodecBadge />
        <IconButton label={t(muted ? "player.unmute" : "player.mute")} onClick={player.toggleMute}>
          {muted ? <MuteIcon className="size-4" /> : <VolumeIcon className="size-4" />}
        </IconButton>
        <Bar label={t("player.volume")} value={muted ? 0 : volume} max={1} onChange={player.setVolume} className="w-24" />
        <CastButton />
        <IconButton
          label={t("player.queue")}
          active={queueOpen}
          onClick={() => useUi.setState({ queueOpen: !queueOpen })}
        >
          <QueueIcon className="size-4" />
        </IconButton>
      </div>
    </footer>
  );
}
