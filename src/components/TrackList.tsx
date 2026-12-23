import { DropdownMenu } from "radix-ui";
import { useTranslation } from "react-i18next";
import { Link, useNavigate } from "react-router";
import { api, toApiError, type Track } from "../lib/api";
import { isMusic, isSpotify, isYoutube, originOf } from "../lib/origin";
import { canDownload, downloadsApi, needsNetwork, useDownloads } from "../lib/downloads";
import { addBlock, artistKey } from "../lib/blocks";
import { isStation } from "../lib/stations";
import { useLiked, useToggleLiked } from "../lib/queries";
import { dragTrack } from "../lib/dnd";
import { currentTrack } from "../lib/queue";
import { useSettings } from "../stores/settings";
import { preview } from "../player/preview";
import { startRadio } from "../player/radio";
import { usePlayer } from "../player/store";
import { toast, useUi } from "../stores/ui";
import HeartIcon from "../assets/icons/heart.svg?react";
import HeartFilledIcon from "../assets/icons/heart-filled.svg?react";
import MoreIcon from "../assets/icons/more.svg?react";
import PlayIcon from "../assets/icons/play.svg?react";
import ShuffleIcon from "../assets/icons/shuffle.svg?react";
import UpIcon from "../assets/icons/chevron-up.svg?react";
import DownIcon from "../assets/icons/chevron-down.svg?react";
import CloseIcon from "../assets/icons/close.svg?react";
import SuggestedIcon from "../assets/icons/sparkle.svg?react";
import { Cover } from "./Cover";
import { DownloadMark, useDownloadAction } from "./Downloads";
import { IconButton, menuContent, menuItem, primaryButton, secondaryButton, Tip } from "./ui";
import { VirtualList } from "./VirtualList";

export function formatTime(seconds: number) {
  const s = Math.floor(seconds);
  return `${Math.floor(s / 60)}:${String(s % 60).padStart(2, "0")}`;
}

export function TrackMenu({ track }: { track: Track }) {
  const { t } = useTranslation();
  const navigate = useNavigate();
  const liked = useLiked().data?.some((x) => x.videoId === track.videoId);
  const toggle = useToggleLiked();
  const { playNext, addToQueue } = usePlayer.getState();
  const act = useDownloadAction();
  const known = isYoutube(track.videoId);
  /** Does it with the Catalog's copy of the song, which one of Spotify's may still lack. */
  const withCopy = (use: (track: Track) => unknown) =>
    known
      ? use(track)
      : api.spotifyFind(track.videoId).then(use, (error) => {
          const { code } = toApiError(error);
          toast(code === "not_found" ? t("spotify.notFound", { title: track.title }) : t(`error.${code}`), "error");
        });
  const copied = known || isSpotify(track.videoId);
  const downloaded = useDownloads((s) => track.videoId in s.downloads);
  const block = (kind: "track" | "artist", id: string, name: string, days?: number) =>
    addBlock(kind, id, name, days).then(
      () => toast(t(days ? "track.snoozed" : "track.blocked", { name })),
      (error) => toast(t(`error.${toApiError(error).code}`), "error"),
    );
  return (
    <DropdownMenu.Root>
      <Tip label={t("track.more", { title: track.title })}>
        <DropdownMenu.Trigger
          aria-label={t("track.more", { title: track.title })}
          className="flex size-8 shrink-0 items-center justify-center rounded-control text-fg-secondary hover:bg-overlay-hover"
        >
          <MoreIcon className="size-4" />
        </DropdownMenu.Trigger>
      </Tip>
      <DropdownMenu.Portal>
        <DropdownMenu.Content align="end" className={menuContent}>
          <DropdownMenu.Item
            className={menuItem}
            onSelect={() => {
              playNext(track);
              toast(t("track.playingNext", { title: track.title }));
            }}
          >
            {t("track.playNext")}
          </DropdownMenu.Item>
          <DropdownMenu.Item
            className={menuItem}
            onSelect={() => {
              addToQueue(track);
              toast(t("track.queued", { title: track.title }));
            }}
          >
            {t("track.addToQueue")}
          </DropdownMenu.Item>
          {copied && (
            <DropdownMenu.Item
              className={menuItem}
              onSelect={() => void withCopy((x) => startRadio({ kind: "track", videoId: x.videoId }, x))}
            >
              {t("radio.start")}
            </DropdownMenu.Item>
          )}
          {!isStation(track.videoId) && (
            <DropdownMenu.Item className={menuItem} onSelect={() => useUi.setState({ addingTrack: track })}>
              {t("track.addToPlaylist")}
            </DropdownMenu.Item>
          )}
          {isMusic(track.videoId) && (
            <DropdownMenu.Item className={menuItem} onSelect={() => toggle.mutate(track)}>
              {t(liked ? "track.unlike" : "track.like")}
            </DropdownMenu.Item>
          )}
          {canDownload(track) && (
            <DropdownMenu.Item
              className={menuItem}
              onSelect={() =>
                void act(downloaded ? downloadsApi.remove([track.videoId]) : downloadsApi.add([track]))
              }
            >
              {t(downloaded ? "downloads.remove" : "downloads.get")}
            </DropdownMenu.Item>
          )}
          {copied && (
            <DropdownMenu.Item
              className={menuItem}
              onSelect={() => void withCopy((x) => useUi.setState({ sourceTrack: x }))}
            >
              {t("track.wrongAudio")}
            </DropdownMenu.Item>
          )}
          {copied && (
            <DropdownMenu.Item
              className={menuItem}
              onSelect={() => void withCopy((x) => useUi.setState({ creditsTrack: x }))}
            >
              {t("track.credits")}
            </DropdownMenu.Item>
          )}
          {originOf(track.videoId) === "local" && (
            <DropdownMenu.Item className={menuItem} onSelect={() => useUi.setState({ taggingId: track.videoId })}>
              {t("local.edit")}
            </DropdownMenu.Item>
          )}
          <DropdownMenu.Item className={menuItem} onSelect={() => block("track", track.videoId, track.title, 30)}>
            {t("track.snooze")}
          </DropdownMenu.Item>
          <DropdownMenu.Item className={menuItem} onSelect={() => block("track", track.videoId, track.title)}>
            {t("track.block")}
          </DropdownMenu.Item>
          {artistKey(track) && (
            <DropdownMenu.Item
              className={menuItem}
              onSelect={() => block("artist", artistKey(track)!, track.artists[0] ?? track.title)}
            >
              {t("track.blockArtist")}
            </DropdownMenu.Item>
          )}
          {track.artistId && (
            <DropdownMenu.Item className={menuItem} onSelect={() => navigate(`/artist/${track.artistId}`)}>
              {t("track.goArtist")}
            </DropdownMenu.Item>
          )}
          {track.album?.browseId && (
            <DropdownMenu.Item className={menuItem} onSelect={() => navigate(`/album/${track.album?.browseId}`)}>
              {t("track.goAlbum")}
            </DropdownMenu.Item>
          )}
        </DropdownMenu.Content>
      </DropdownMenu.Portal>
    </DropdownMenu.Root>
  );
}

export function LikeButton({ track, liked }: { track: Track; liked: boolean }) {
  const { t } = useTranslation();
  const toggle = useToggleLiked();
  return (
    <IconButton label={t(liked ? "track.unlike" : "track.like")} active={liked} onClick={() => toggle.mutate(track)}>
      {liked ? <HeartFilledIcon className="size-4" /> : <HeartIcon className="size-4" />}
    </IconButton>
  );
}

export function PlayButtons({ tracks }: { tracks: Track[] }) {
  const { t } = useTranslation();
  const { playQueue } = usePlayer.getState();
  return (
    <div className="flex gap-2">
      <button
        type="button"
        className={primaryButton}
        disabled={!tracks.length}
        onClick={() => playQueue(tracks, 0, { shuffle: false })}
      >
        <PlayIcon className="size-3.5" />
        {t("track.playAll")}
      </button>
      <button
        type="button"
        className={secondaryButton}
        disabled={!tracks.length}
        onClick={() => playQueue(tracks, 0, { shuffle: true })}
      >
        <ShuffleIcon className="size-3.5" />
        {t("track.shuffle")}
      </button>
    </div>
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
      <SuggestedIcon className="size-3.5" />
    </span>
  );
}

export function TrackList({
  tracks,
  onMove,
  onRemove,
}: {
  tracks: Track[];
  onMove?: (from: number, to: number) => void;
  onRemove?: (track: Track) => void;
}) {
  const { t } = useTranslation();
  const playingId = usePlayer((s) => currentTrack(s.queue)?.videoId);
  const liked = new Set(useLiked().data?.map((x) => x.videoId));
  const compact = useSettings((s) => s.compact);
  const kept = useDownloads();
  const height = compact ? 44 : 56;
  return (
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
        return (
          <div
            data-testid="track-row"
            {...dragTrack(track)}
            {...holdToPreview(track, play)}
            aria-current={playing ? "true" : undefined}
            style={{ height }}
            className={`group flex items-center gap-3 rounded-control px-2 hover:bg-overlay-hover ${
              playing ? "bg-overlay-selected" : ""
            } ${stuck ? "opacity-50" : ""}`}
          >
            <button
              type="button"
              aria-label={t("track.play", { title: track.title })}
              className={`w-8 shrink-0 text-center font-mono text-[12px] ${playing ? "text-accent" : "text-fg-secondary"}`}
              onClick={(e) => {
                e.stopPropagation();
                play();
              }}
            >
              <span className="group-hover:hidden">{playing ? "♪" : index + 1}</span>
              <PlayIcon className="mx-auto hidden size-3.5 group-hover:block" />
            </button>
            <Cover url={track.thumbnailUrl} size={compact ? 32 : 40} alt={track.album?.title ?? track.title} />
            <div className="min-w-0 flex-[2]">
              <div className={`truncate font-semibold ${playing ? "text-accent" : ""}`}>{track.title}</div>
              <div className="truncate text-[13px] text-fg-secondary">{track.artists.join(", ")}</div>
            </div>
            {track.suggested && <SuggestedMark />}
            <DownloadMark track={track} />
            {/* Clicks on row controls must not also start playback. */}
            <div className="flex min-w-0 flex-1 items-center justify-end gap-1" onClick={(e) => e.stopPropagation()}>
              <div className="min-w-0 flex-1 truncate text-[13px] text-fg-secondary">
                {track.album?.browseId ? (
                  <Link to={`/album/${track.album.browseId}`} className="hover:underline">
                    {track.album.title}
                  </Link>
                ) : (
                  track.album?.title
                )}
              </div>
              {onMove && (
                <>
                  <IconButton label={t("track.moveUp")} disabled={index === 0} onClick={() => onMove(index, index - 1)}>
                    <UpIcon className="size-4" />
                  </IconButton>
                  <IconButton
                    label={t("track.moveDown")}
                    disabled={index === tracks.length - 1}
                    onClick={() => onMove(index, index + 1)}
                  >
                    <DownIcon className="size-4" />
                  </IconButton>
                </>
              )}
              {onRemove && (
                <IconButton label={t("track.remove")} onClick={() => onRemove(track)}>
                  <CloseIcon className="size-4" />
                </IconButton>
              )}
              {isMusic(track.videoId) && <LikeButton track={track} liked={liked.has(track.videoId)} />}
              <span className="w-12 text-right font-mono text-[12px] text-fg-secondary">
                {track.durationSec ? formatTime(track.durationSec) : ""}
              </span>
              <TrackMenu track={track} />
            </div>
          </div>
        );
      }}
    />
  );
}
