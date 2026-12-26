/** What can be done with a Track: behind the button of its row, or by right click and the menu key. */
import { DropdownMenu } from "radix-ui";
import { useRef, type FunctionComponent, type MouseEvent, type SVGProps } from "react";
import { useTranslation } from "react-i18next";
import { useNavigate } from "react-router";
import AlbumIcon from "../assets/icons/album.svg?react";
import ArtistIcon from "../assets/icons/artist.svg?react";
import ClockIcon from "../assets/icons/clock.svg?react";
import CloseIcon from "../assets/icons/close.svg?react";
import DownloadIcon from "../assets/icons/download.svg?react";
import EditIcon from "../assets/icons/edit.svg?react";
import HeartFilledIcon from "../assets/icons/heart-filled.svg?react";
import HeartIcon from "../assets/icons/heart.svg?react";
import InfoIcon from "../assets/icons/info.svg?react";
import MoreIcon from "../assets/icons/more.svg?react";
import NextIcon from "../assets/icons/next.svg?react";
import PlusIcon from "../assets/icons/plus.svg?react";
import QueueIcon from "../assets/icons/queue.svg?react";
import PreviewIcon from "../assets/icons/speaker.svg?react";
import RadioIcon from "../assets/icons/radio.svg?react";
import AboutIcon from "../assets/icons/sparkle.svg?react";
import SwapIcon from "../assets/icons/swap-match.svg?react";
import { api, toApiError, type Track } from "../lib/api";
import { addBlock, artistKey } from "../lib/blocks";
import { canDownload, downloadsApi, useDownloads } from "../lib/downloads";
import { isMusic, isSpotify, isYoutube, originOf } from "../lib/origin";
import { useLiked, useToggleLiked } from "../lib/queries";
import { isStation } from "../lib/stations";
import { useFail } from "../lib/useFail";
import { canPreview, preview, usePreview } from "../player/preview";
import { startRadio } from "../player/radio";
import { usePlayer } from "../player/store";
import { toast, useUi } from "../stores/ui";
import { useDownloadAction } from "./Downloads";
import { menuContent, menuItem, menuLine, menuPadding, Tip } from "./ui";

type Icon = FunctionComponent<SVGProps<SVGSVGElement>>;

function Items({ track }: { track: Track }) {
  const { t } = useTranslation();
  const navigate = useNavigate();
  const liked = useLiked().data?.some((x) => x.videoId === track.videoId);
  const toggle = useToggleLiked();
  const act = useDownloadAction();
  const fail = useFail();
  const known = isYoutube(track.videoId);
  /** Does it with the Catalog's copy of the song, which one of Spotify's may still lack. */
  const withCopy = (use: (track: Track) => unknown) =>
    known
      ? use(track)
      : api.spotifyFind(track.videoId).then(use, (error) => {
          if (toApiError(error).code === "not_found") toast(t("spotify.notFound", { title: track.title }), "error");
          else fail(error);
        });
  const copied = known || isSpotify(track.videoId);
  const downloaded = useDownloads((s) => track.videoId in s.downloads);
  const block = (kind: "track" | "artist", id: string, name: string, days?: number) =>
    void addBlock(kind, id, name, days).then(() => toast(t(days ? "track.snoozed" : "track.blocked", { name })), fail);
  const artist = artistKey(track);
  const previewing = usePreview((s) => s.track?.videoId === track.videoId);

  const groups: [boolean, Icon, string, () => unknown][][] = [
    [
      [
        true,
        NextIcon,
        "track.playNext",
        () => {
          usePlayer.getState().playNext(track);
          toast(t("track.playingNext", { title: track.title }));
        },
      ],
      [
        true,
        QueueIcon,
        "track.addToQueue",
        () => {
          usePlayer.getState().addToQueue(track);
          toast(t("track.queued", { title: track.title }));
        },
      ],
      [canPreview(), PreviewIcon, previewing ? "preview.stop" : "preview.start", () => (previewing ? preview.stop() : preview.start(track))],
      [copied, RadioIcon, "radio.start", () => withCopy((x) => startRadio({ kind: "track", videoId: x.videoId }, x))],
    ],
    [
      [!isStation(track.videoId), PlusIcon, "track.addToPlaylist", () => useUi.setState({ addingTrack: track })],
      [isMusic(track.videoId), liked ? HeartFilledIcon : HeartIcon, liked ? "track.unlike" : "track.like", () => toggle.mutate(track)],
      [
        canDownload(track),
        DownloadIcon,
        downloaded ? "downloads.remove" : "downloads.get",
        () => act(downloaded ? downloadsApi.remove([track.videoId]) : downloadsApi.add([track])),
      ],
    ],
    [
      [!!track.artistId, ArtistIcon, "track.goArtist", () => navigate(`/artist/${track.artistId}`)],
      [!!track.album?.browseId, AlbumIcon, "track.goAlbum", () => navigate(`/album/${track.album?.browseId}`)],
      [isMusic(track.videoId), AboutIcon, "about.title", () => useUi.setState({ aboutTrack: track })],
      [copied, InfoIcon, "track.credits", () => withCopy((x) => useUi.setState({ creditsTrack: x }))],
      [copied, SwapIcon, "track.wrongAudio", () => withCopy((x) => useUi.setState({ sourceTrack: x }))],
      [originOf(track.videoId) === "local", EditIcon, "local.edit", () => useUi.setState({ taggingId: track.videoId })],
    ],
    [
      [true, ClockIcon, "track.snooze", () => block("track", track.videoId, track.title, 30)],
      [true, CloseIcon, "track.block", () => block("track", track.videoId, track.title)],
      [!!artist, CloseIcon, "track.blockArtist", () => block("artist", artist!, track.artists[0] ?? track.title)],
    ],
  ];
  return groups
    .map((group) => group.filter(([shown]) => shown))
    .filter((group) => group.length > 0)
    .map((group, i) => (
      <DropdownMenu.Group key={group[0][2]}>
        {i > 0 && <DropdownMenu.Separator className={menuLine} />}
        {group.map(([, Icon, name, run]) => (
          <DropdownMenu.Item key={name} className={menuItem} onSelect={() => void run()}>
            <Icon aria-hidden className="size-[18px] shrink-0 text-fg-secondary" />
            {t(name)}
          </DropdownMenu.Item>
        ))}
      </DropdownMenu.Group>
    ));
}

export function TrackMenu({ track, className = "" }: { track: Track; className?: string }) {
  const { t } = useTranslation();
  const label = t("track.more", { title: track.title });
  return (
    <DropdownMenu.Root>
      <Tip label={label}>
        <DropdownMenu.Trigger
          aria-label={label}
          className={`flex size-9 shrink-0 items-center justify-center rounded-full text-fg-secondary hover:bg-overlay-hover hover:text-fg-primary ${className}`}
        >
          <MoreIcon className="size-[18px]" />
        </DropdownMenu.Trigger>
      </Tip>
      <DropdownMenu.Portal>
        <DropdownMenu.Content align="end" collisionPadding={menuPadding} className={menuContent}>
          <Items track={track} />
        </DropdownMenu.Content>
      </DropdownMenu.Portal>
    </DropdownMenu.Root>
  );
}

/** Opens the same menu at the pointer; the menu key and Shift+F10 come here too. */
export const trackContext = (track: Track) => ({
  onContextMenu: (e: MouseEvent) => {
    e.preventDefault();
    useUi.setState({ trackMenu: { track, x: e.clientX, y: e.clientY } });
  },
});

/** One for the whole app, where `trackContext` asks for it. */
export function TrackContextMenu() {
  const asked = useUi((s) => s.trackMenu);
  const from = useRef<HTMLElement | null>(null);
  if (!asked) return null;
  return (
    <DropdownMenu.Root open modal={false} onOpenChange={(open) => !open && useUi.setState({ trackMenu: null })}>
      <DropdownMenu.Trigger asChild>
        <span aria-hidden className="pointer-events-none fixed size-0" style={{ left: asked.x, top: asked.y }} />
      </DropdownMenu.Trigger>
      <DropdownMenu.Portal>
        <DropdownMenu.Content
          align="start"
          collisionPadding={menuPadding} className={menuContent}
          ref={(content) => {
            if (content && !from.current) from.current = document.activeElement as HTMLElement | null;
          }}
          onCloseAutoFocus={(e) => {
            e.preventDefault();
            from.current?.focus();
          }}
        >
          <Items track={asked.track} />
        </DropdownMenu.Content>
      </DropdownMenu.Portal>
    </DropdownMenu.Root>
  );
}
