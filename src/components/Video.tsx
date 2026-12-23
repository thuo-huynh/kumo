/** The picture of a video, following the sound that the engine plays (ADR-0021). */
import { useQuery } from "@tanstack/react-query";
import { useEffect, useRef, useState, useSyncExternalStore, type ReactNode } from "react";
import { useTranslation } from "react-i18next";
import NoteIcon from "../assets/icons/music-note.svg?react";
import VideoIcon from "../assets/icons/video.svg?react";
import type { Track } from "../lib/api";
import { canWatch, useVideo, videoApi } from "../lib/video";
import { follow } from "../lib/videoSync";
import { onTick, output, usePlayer, useProgress } from "../player/store";
import { useSpeed } from "../player/speed";
import { formatTime } from "../lib/formatTime";
import { IconButton, primaryButton, smallButton } from "./ui";

/** Versions this close in length are the same recording, and go on at the same place. */
const SAME_SEC = 3;
/** While the sound is stopped the picture stands still, so it may be put right at once. */
const STILL_SEC = 0.1;
/** The longest a jump of the picture is expected to take. */
const MOST_DELAY = 3;

function onVisibility(changed: () => void) {
  document.addEventListener("visibilitychange", changed);
  return () => document.removeEventListener("visibilitychange", changed);
}
const useVisible = () => useSyncExternalStore(onVisibility, () => !document.hidden);

/** Changes what plays for `of`; `null` goes back to the song itself. */
function playInstead(of: Track, video: Track | null) {
  const before = useVideo.getState().instead?.video ?? of;
  const now = video ?? of;
  const same = Math.abs(before.durationSec - now.durationSec) <= SAME_SEC;
  // It was just chosen, so nothing changes it again by itself.
  useVideo.setState({ askedFor: null, instead: video && { of: of.videoId, video } });
  usePlayer.getState().reload(same ? useProgress.getState().positionSec : 0);
}

function Picture({ videoId, onFail, className }: { videoId: string; onFail: () => void; className: string }) {
  const { t } = useTranslation();
  const ref = useRef<HTMLVideoElement>(null);
  const [fresh, setFresh] = useState(false);
  const { data: stream, isError } = useQuery({
    queryKey: ["video", "stream", videoId, fresh],
    queryFn: () => videoApi.stream(videoId, fresh),
    staleTime: 4 * 60 * 1000,
    gcTime: 0,
    retry: false,
  });
  useEffect(() => {
    if (isError) onFail();
  }, [isError, onFail]);

  const url = stream?.url;
  useEffect(() => {
    const video = ref.current;
    if (!video || !url) return;
    let jumpedAt = 0;
    /** How long a jump takes, so that the next one lands where the sound will be. */
    let delay = 0;
    video.src = url;
    const step = () => {
      if (video.readyState < 1 || video.seeking) return;
      const sound = output.getPosition();
      const drift = video.currentTime - sound;
      video.dataset.drift = drift.toFixed(3);
      if (usePlayer.getState().status !== "playing") {
        video.pause();
        if (Math.abs(drift) > STILL_SEC) video.currentTime = sound;
        return;
      }
      const nudge = follow(drift, useSpeed.getState().speed);
      if (nudge.seek) {
        jumpedAt = performance.now();
        video.currentTime = sound + delay;
      } else video.playbackRate = nudge.rate;
      if (video.paused) void video.play().catch(() => {});
    };
    const onSeeked = () => {
      if (jumpedAt) delay = Math.min((performance.now() - jumpedAt) / 1000, MOST_DELAY);
      jumpedAt = 0;
    };
    // An address can go stale; a new one is asked for once.
    const onError = () => (fresh ? onFail() : setFresh(true));
    video.addEventListener("seeked", onSeeked);
    video.addEventListener("error", onError);
    video.addEventListener("loadedmetadata", step);
    const off = [onTick(step), usePlayer.subscribe(step), useProgress.subscribe(step)];
    return () => {
      off.forEach((stop) => stop());
      video.removeEventListener("seeked", onSeeked);
      video.removeEventListener("error", onError);
      video.removeEventListener("loadedmetadata", step);
      // Stops the download and the decoder too.
      video.removeAttribute("src");
      video.load();
    };
  }, [url, fresh, onFail]);

  return (
    <video
      ref={ref}
      muted
      playsInline
      disablePictureInPicture
      disableRemotePlayback
      aria-label={t("video.title")}
      className={`bg-black ${className}`}
    />
  );
}

/** A song with only a still cover: its music video, or a choice of what may be it. */
function MusicVideos({ track }: { track: Track }) {
  const { t } = useTranslation();
  const { data, isPending } = useQuery({
    queryKey: ["video", "find", track.videoId],
    queryFn: () => videoApi.find(track),
    staleTime: Infinity,
    retry: false,
  });
  const asked = useVideo((s) => s.askedFor === track.videoId);
  const sure = data?.sure;
  useEffect(() => {
    if (asked && sure) playInstead(track, sure);
  }, [asked, sure, track]);
  if (isPending) return <p className="text-fg-secondary">{t("video.looking")}</p>;
  if (sure) {
    return (
      <button type="button" className={primaryButton} onClick={() => playInstead(track, sure)}>
        {t("video.watch")}
      </button>
    );
  }
  if (!data?.others.length) return <p className="text-fg-secondary">{t("video.none")}</p>;
  return (
    <section aria-label={t("video.choose")} className="w-full max-w-xl text-left">
      <h3 className="mb-2 text-fg-secondary">{t("video.choose")}</h3>
      <ul className="max-h-48 overflow-y-auto">
        {data.others.map((other) => (
          <li key={other.videoId}>
            <button
              type="button"
              className="flex w-full items-center gap-3 rounded-surface px-3 py-2 text-left hover:bg-overlay-hover"
              onClick={() => playInstead(track, other)}
            >
              <span className="min-w-0 flex-1">
                <span className="block truncate font-semibold">{other.title}</span>
                <span className="block truncate text-[13px] text-fg-secondary">{other.artists.join(", ")}</span>
              </span>
              <span className="font-mono text-[11px] text-fg-secondary">
                {other.durationSec > 0 && formatTime(other.durationSec)}
              </span>
            </button>
          </li>
        ))}
      </ul>
    </section>
  );
}

/** The picture where there is one; `cover` stands in for it. `small` leaves out what goes with it. */
export function Watch({ track, cover, small, className }: { track: Track; cover: ReactNode; small?: boolean; className: string }) {
  const { t } = useTranslation();
  const on = useVideo((s) => s.on) && canWatch(track);
  const instead = useVideo((s) => (s.instead?.of === track.videoId ? s.instead.video : null));
  const visible = useVisible();
  const [failed, setFailed] = useState<string | null>(null);
  const [fail] = useState(() => (id: string) => () => setFailed(id));
  const id = instead?.videoId ?? track.videoId;
  const { data: moves } = useQuery({
    queryKey: ["video", "moves", id],
    queryFn: () => videoApi.hasPicture(id),
    enabled: on && !instead,
    staleTime: Infinity,
    retry: false,
  });
  const onFail = useRef({ id: "", call: () => {} });
  if (onFail.current.id !== id) onFail.current = { id, call: fail(id) };
  const picture = on && visible && failed !== id && (instead !== null || moves === true);
  return (
    <>
      {picture ? <Picture key={id} videoId={id} onFail={onFail.current.call} className={className} /> : cover}
      {on && !small && failed === id && <p className="text-fg-secondary">{t("video.failed")}</p>}
      {on && !small && !instead && moves === false && <MusicVideos key={track.videoId} track={track} />}
    </>
  );
}

/** Back to the song itself while its music video plays. */
export function AudioOnly({ track }: { track: Track }) {
  const { t } = useTranslation();
  const instead = useVideo((s) => s.on && s.instead?.of === track.videoId);
  if (!instead) return null;
  return (
    <button type="button" className={smallButton} onClick={() => playInstead(track, null)}>
      <NoteIcon aria-hidden className="size-4" />
      {t("video.back")}
    </button>
  );
}

export function VideoButton({ track }: { track: Track }) {
  const { t } = useTranslation();
  const on = useVideo((s) => s.on);
  if (!canWatch(track)) return null;
  return (
    <IconButton
      label={t(on ? "video.hide" : "video.show")}
      active={on}
      onClick={() => useVideo.setState({ on: !on, askedFor: on ? null : track.videoId })}
    >
      <VideoIcon className="size-[18px]" />
    </IconButton>
  );
}
