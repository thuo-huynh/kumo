import { useState } from "react";
import { useTranslation } from "react-i18next";
import { Link } from "react-router";
import type { Track } from "../lib/api";
import { isMusic } from "../lib/origin";
import { needsNetwork, useDownloads } from "../lib/downloads";
import { useLiked, useToggleLiked } from "../lib/queries";
import { formatTime } from "../lib/formatTime";
import { dragTrack } from "../lib/dnd";
import { currentTrack } from "../lib/queue";
import { useSettings } from "../stores/settings";
import { preview } from "../player/preview";
import { usePlayer } from "../player/store";
import HeartIcon from "../assets/icons/heart.svg?react";
import HeartFilledIcon from "../assets/icons/heart-filled.svg?react";
import PlayIcon from "../assets/icons/play.svg?react";
import ShuffleIcon from "../assets/icons/shuffle.svg?react";
import UpIcon from "../assets/icons/chevron-up.svg?react";
import DownIcon from "../assets/icons/chevron-down.svg?react";
import CloseIcon from "../assets/icons/close.svg?react";
import SuggestedIcon from "../assets/icons/sparkle.svg?react";
import { Cover } from "./Cover";
import { DownloadMark } from "./Downloads";
import { trackContext, TrackMenu } from "./TrackMenu";
import { caps, IconButton, secondaryButton, Tip } from "./ui";
import { VirtualList } from "./VirtualList";

export function LikeButton({ track, liked }: { track: Track; liked: boolean }) {
  const { t } = useTranslation();
  const toggle = useToggleLiked();
  return (
    <IconButton label={t(liked ? "track.unlike" : "track.like")} active={liked} className="!size-9" onClick={() => toggle.mutate(track)}>
      {liked ? <HeartFilledIcon className="size-[18px]" /> : <HeartIcon className="size-[18px]" />}
    </IconButton>
  );
}

/** The large round button a page's music starts with. */
export function PlayCircle({ label, disabled, onClick, size = 68 }: { label: string; disabled?: boolean; onClick: () => void; size?: number }) {
  return (
    <Tip label={label}>
      <button
        type="button"
        aria-label={label}
        disabled={disabled}
        className="flex shrink-0 items-center justify-center rounded-full bg-accent text-accent-on transition-transform hover:bg-accent-hover active:scale-[.96] active:bg-accent-pressed disabled:opacity-40"
        style={{ width: size, height: size }}
        onClick={onClick}
      >
        <PlayIcon style={{ width: size * 0.36, height: size * 0.36 }} />
      </button>
    </Tip>
  );
}

export function PlayButtons({ tracks }: { tracks: Track[] }) {
  const { t } = useTranslation();
  const { playQueue } = usePlayer.getState();
  return (
    <>
      <PlayCircle label={t("track.playAll")} disabled={!tracks.length} onClick={() => playQueue(tracks, 0, { shuffle: false })} />
      <button
        type="button"
        className={secondaryButton}
        disabled={!tracks.length}
        onClick={() => playQueue(tracks, 0, { shuffle: true })}
      >
        <ShuffleIcon className="size-[18px]" />
        {t("track.shuffle")}
      </button>
    </>
  );
}

const HOLD_MS = 500;
let holding: ReturnType<typeof setTimeout> | undefined;
let previewed = false;

/** A click plays; holding the button down previews until it is released. */
function holdToPreview(track: Track, play: () => void) {
  const end = () => {
    clearTimeout(holding);
    if (previewed) preview.stop();
  };
  return {
    onPointerDown: (e: React.PointerEvent) => {
      previewed = false;
      if (e.button !== 0 || (e.target as Element).closest("button, a")) return;
      holding = setTimeout(() => {
        previewed = true;
        void preview.start(track);
      }, HOLD_MS);
    },
    onPointerUp: end,
    onPointerLeave: end,
    onPointerCancel: end,
    onClick: () => {
      if (!previewed) play();
      previewed = false;
    },
  };
}

export function SuggestedMark() {
  const { t } = useTranslation();
  return (
    <span role="img" aria-label={t("radio.suggested")} title={t("radio.suggested")} className="shrink-0 text-accent">
      <SuggestedIcon className="size-4" />
    </span>
  );
}

/** Beside the Track that is playing. It stands still (ADR-0004). */
export function PlayingMark() {
  return (
    <svg aria-hidden viewBox="0 0 16 16" fill="currentColor" className="size-4 text-accent">
      <rect x="1" y="6" width="3" height="8" />
      <rect x="6.5" y="2" width="3" height="12" />
      <rect x="12" y="8" width="3" height="6" />
    </svg>
  );
}

/** The row being dragged, for lists that can be put in another order. */
let dragged = -1;

export function TrackList({
  tracks,
  album,
  from,
  onMove,
  onRemove,
}: {
  tracks: Track[];
  /** On an Album's own page, its artists: no covers, and no artists where they are the same. */
  album?: string[];
  /** On a Blend, whose taste each Track is from. */
  from?: string[];
  onMove?: (from: number, to: number) => void;
  onRemove?: (track: Track) => void;
}) {
  const { t } = useTranslation();
  const playingId = usePlayer((s) => currentTrack(s.queue)?.videoId);
  const liked = new Set(useLiked().data?.map((x) => x.videoId));
  const compact = useSettings((s) => s.compact);
  const kept = useDownloads();
  const [target, setTarget] = useState(-1);
  if (!tracks.length) return null;
  const height = album ? (compact ? 40 : 48) : compact ? 44 : 56;
  const cols = `track-cols px-3 ${album ? "" : from ? "has-extra has-from" : "has-extra"}`;
  const buttons = 2 + (onMove ? 2 : 0) + (onRemove ? 1 : 0);
  return (
    <div className="track-list -mx-3" style={{ "--actions": `${buttons * 36 + 64}px` } as React.CSSProperties}>
      <div aria-hidden className="px-3">
        <div className={`h-9 border-b border-hairline-subtle !px-0 ${cols}`}>
          <span className={caps}>#</span>
          <span className={caps}>{t("list.title")}</span>
          {!album && <span className={`track-extra ${caps}`}>{t("list.album")}</span>}
          {from && <span className={`track-from ${caps}`}>{t("list.from")}</span>}
          <span className={`pr-9 text-right ${caps}`}>{t("list.duration")}</span>
        </div>
      </div>
      <div className="pt-1.5">
        <VirtualList
          // Row heights are measured once, so a new density remounts the list.
          key={height}
          count={tracks.length}
          rowHeight={height}
          row={(index) => {
            const track = tracks[index];
            const playing = track.videoId === playingId;
            const stuck = needsNetwork(track, kept);
            const play = () => usePlayer.getState().playQueue(tracks, index);
            const drag = dragTrack(track);
            const by = track.artists.join(", ");
            return (
              <div
                data-testid="track-row"
                {...drag}
                {...trackContext(track)}
                {...holdToPreview(track, play)}
                {...(onMove && {
                  onDragStart: (e) => {
                    dragged = index;
                    drag.onDragStart(e);
                  },
                  onDragEnd: () => {
                    dragged = -1;
                    setTarget(-1);
                  },
                  onDragOver: (e) => {
                    if (dragged < 0) return;
                    e.preventDefault();
                    setTarget(index);
                  },
                  onDrop: (e) => {
                    if (dragged < 0) return;
                    e.preventDefault();
                    if (dragged !== index) onMove(dragged, index);
                    dragged = -1;
                    setTarget(-1);
                  },
                })}
                aria-current={playing ? "true" : undefined}
                style={{ height }}
                className={`group rounded-surface hover:bg-overlay-hover ${cols} ${playing ? "bg-accent-tint" : ""} ${stuck ? "opacity-50" : ""} ${
                  target !== index ? "" : dragged > index ? "shadow-[inset_0_2px_0_var(--k-accent-base)]" : "shadow-[inset_0_-2px_0_var(--k-accent-base)]"
                }`}
              >
                <button
                  type="button"
                  aria-label={t("track.play", { title: track.title })}
                  className="flex h-9 w-9 items-center font-mono text-[12px] text-fg-secondary"
                  onClick={(e) => {
                    e.stopPropagation();
                    play();
                  }}
                >
                  <span className="group-focus-within:hidden group-hover:hidden">
                    {playing ? <PlayingMark /> : String(index + 1).padStart(2, "0")}
                  </span>
                  <PlayIcon className="hidden size-4 text-fg-primary group-focus-within:block group-hover:block" />
                </button>
                <div className="flex min-w-0 items-center gap-3.5">
                  {!album && <Cover url={track.thumbnailUrl} size={compact ? 34 : 44} alt="" />}
                  <div className="min-w-0 flex-1">
                    <div className={`truncate text-[14px] leading-[1.35] font-semibold ${playing ? "text-accent" : ""}`}>{track.title}</div>
                    {(!album || by !== album.join(", ")) && <div className="truncate text-[13px] leading-[1.35] text-fg-secondary">{by}</div>}
                  </div>
                  {track.suggested && <SuggestedMark />}
                  <DownloadMark track={track} />
                </div>
                {!album && (
                  <div className="track-extra truncate text-[13px] text-fg-secondary">
                    {track.album?.browseId ? (
                      <Link to={`/album/${track.album.browseId}`} className="hover:underline" onClick={(e) => e.stopPropagation()}>
                        {track.album.title}
                      </Link>
                    ) : (
                      track.album?.title
                    )}
                  </div>
                )}
                {from && <div className="track-from truncate first-letter:uppercase font-mono text-[12px] text-fg-secondary">{from[index]}</div>}
                {/* Clicks on row controls must not also start playback. */}
                <div className="flex items-center justify-end" onClick={(e) => e.stopPropagation()}>
                  {onMove && (
                    <>
                      <IconButton label={t("track.moveUp")} className="!size-9" disabled={index === 0} onClick={() => onMove(index, index - 1)}>
                        <UpIcon className="size-4" />
                      </IconButton>
                      <IconButton
                        label={t("track.moveDown")}
                        className="!size-9"
                        disabled={index === tracks.length - 1}
                        onClick={() => onMove(index, index + 1)}
                      >
                        <DownIcon className="size-4" />
                      </IconButton>
                    </>
                  )}
                  {onRemove && (
                    <IconButton label={t("track.remove")} className="!size-9" onClick={() => onRemove(track)}>
                      <CloseIcon className="size-4" />
                    </IconButton>
                  )}
                  {isMusic(track.videoId) && <LikeButton track={track} liked={liked.has(track.videoId)} />}
                  <span className="w-14 text-right font-mono text-[12px] text-fg-secondary">
                    {track.durationSec ? formatTime(track.durationSec) : ""}
                  </span>
                  <TrackMenu track={track} />
                </div>
              </div>
            );
          }}
        />
      </div>
    </div>
  );
}
