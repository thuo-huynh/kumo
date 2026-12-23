import { isTauri } from "@tauri-apps/api/core";
import { getCurrentWindow, LogicalSize } from "@tauri-apps/api/window";
import { useEffect } from "react";
import { useTranslation } from "react-i18next";
import ExpandIcon from "../assets/icons/expand.svg?react";
import SquareIcon from "../assets/icons/mini-square.svg?react";
import StripIcon from "../assets/icons/mini-strip.svg?react";
import WideIcon from "../assets/icons/mini-wide.svg?react";
import { isMusic } from "../lib/origin";
import { useLiked } from "../lib/queries";
import { useCoverWash } from "../lib/useCoverColor";
import { useNowTrack } from "../lib/useNowTrack";
import { useUi, type MiniSize } from "../stores/ui";
import { Cover } from "./Cover";
import { LyricsPanel } from "./Lyrics";
import { Progress, Transport } from "./PlayerBar";
import { LikeButton } from "./TrackList";
import { IconButton } from "./ui";
import { VideoButton, Watch } from "./Video";

export const MINI_SIZES: Record<MiniSize, [number, number]> = {
  strip: [480, 132],
  square: [320, 420],
  wide: [720, 420],
};
/** Matches tauri.conf.json. */
const FULL_MIN: [number, number] = [960, 600];

/** Shrinks the one window and keeps it on top; returns how to put it back. */
async function shrink(size: MiniSize, before: { full?: { size: [number, number]; maximized: boolean } }) {
  const appWindow = getCurrentWindow();
  if (!before.full) {
    const maximized = await appWindow.isMaximized();
    if (maximized) await appWindow.unmaximize();
    const inner = (await appWindow.innerSize()).toLogical(await appWindow.scaleFactor());
    before.full = { size: [inner.width, inner.height], maximized };
  }
  const wanted = new LogicalSize(...MINI_SIZES[size]);
  await appWindow.setMinSize(wanted);
  await appWindow.setSize(wanted);
  await appWindow.setAlwaysOnTop(true);
}

const remembered: Parameters<typeof shrink>[1] = {};

async function restore() {
  const appWindow = getCurrentWindow();
  const { full } = remembered;
  if (!full) return;
  remembered.full = undefined;
  await appWindow.setAlwaysOnTop(false);
  await appWindow.setSize(new LogicalSize(...full.size));
  await appWindow.setMinSize(new LogicalSize(...FULL_MIN));
  if (full.maximized) await appWindow.maximize();
}

export function useMiniWindow() {
  const size = useUi((s) => s.mini);
  useEffect(() => {
    if (!isTauri()) return;
    void (size ? shrink(size, remembered) : restore());
  }, [size]);
}

/** Its size and the way back. Over the picture in the square size. */
function Controls({ size, over }: { size: MiniSize; over?: boolean }) {
  const { t } = useTranslation();
  const track = useNowTrack();
  const icons = { strip: StripIcon, square: SquareIcon, wide: WideIcon };
  return (
    <div className={`flex shrink-0 items-center ${over ? "rounded-full bg-[rgba(0,0,0,.66)] px-1 [&_button]:!text-white" : ""}`}>
      {track && size !== "strip" && <VideoButton track={track} />}
      <span role="group" aria-label={t("mini.size")} className="flex">
        {(["strip", "square", "wide"] as const).map((name) => {
          const Icon = icons[name];
          return (
            <IconButton key={name} label={t(`mini.${name}`)} active={size === name} className="!size-8" onClick={() => useUi.setState({ mini: name })}>
              <Icon className="size-4" />
            </IconButton>
          );
        })}
      </span>
      <IconButton label={t("mini.full")} className="!size-8" onClick={() => useUi.setState({ mini: null })}>
        <ExpandIcon className="size-[18px]" />
      </IconButton>
    </div>
  );
}

/** A mode of the main window, so there is one Player and nothing to keep in sync. */
export function MiniPlayer({ size }: { size: MiniSize }) {
  const { t } = useTranslation();
  const track = useNowTrack();
  const liked = useLiked().data?.some((x) => x.videoId === track?.videoId) ?? false;
  const wash = useCoverWash(track?.thumbnailUrl);
  const cover = (px: number, className = "") => (
    <div data-tauri-drag-region="deep" className={`shrink-0 overflow-hidden ${className}`} style={{ width: px, height: px }}>
      {track ? (
        size === "strip" ? (
          <Cover url={track.thumbnailUrl} size={px} alt={track.album?.title ?? track.title} />
        ) : (
          <Watch
            track={track}
            small
            className="size-full object-contain"
            cover={<Cover url={track.thumbnailUrl} size={px} alt={track.album?.title ?? track.title} className={size === "square" ? "!rounded-none" : ""} />}
          />
        )
      ) : (
        <div className="size-full bg-overlay-hover" />
      )}
    </div>
  );
  const title = (
    <div data-tauri-drag-region="deep" className="min-w-0 flex-1">
      <div className="truncate leading-[1.35] font-semibold">{track?.title ?? t("player.empty")}</div>
      <div className="truncate text-[13px] leading-[1.35] text-fg-secondary">{track?.artists.join(", ")}</div>
    </div>
  );
  const like = track && isMusic(track.videoId) && <LikeButton track={track} liked={liked} />;
  return (
    <div
      role="region"
      aria-label={t("shortcuts.miniPlayer")}
      data-tauri-drag-region
      className="fixed inset-0 z-70 flex flex-col overflow-hidden bg-bg-base"
      style={wash ? { backgroundImage: `linear-gradient(115deg, ${wash}, transparent 85%)` } : undefined}
    >
      {size === "strip" && (
        <div data-tauri-drag-region className="flex min-h-0 flex-1 items-center gap-4 p-3">
          {cover(108)}
          <div data-tauri-drag-region className="flex min-w-0 flex-1 flex-col gap-1.5">
            <div data-tauri-drag-region className="flex items-center gap-1">
              {title}
              {like}
              <Controls size={size} />
            </div>
            <div className="flex items-center gap-3">
              <Transport size="small" short />
              <Progress bare="end" />
            </div>
          </div>
        </div>
      )}
      {size === "square" && (
        <>
          <div className="relative">
            {cover(320)}
            <div className="absolute top-2 right-2">
              <Controls size={size} over />
            </div>
          </div>
          <Progress bare="both" />
          <div data-tauri-drag-region className="flex min-h-0 flex-1 items-center gap-2 pr-3 pl-[18px]">
            {title}
            <Transport size="small" short />
          </div>
        </>
      )}
      {size === "wide" && (
        <div data-tauri-drag-region className="flex min-h-0 flex-1 gap-8 p-4">
          <div data-tauri-drag-region className="flex w-[260px] shrink-0 flex-col gap-3">
            {cover(260)}
            <div className="flex items-center gap-1">
              {title}
              {like}
            </div>
            <div className="flex justify-center">
              <Transport size="small" short />
            </div>
          </div>
          <div data-tauri-drag-region className="flex min-w-0 flex-1 flex-col">
            <div data-tauri-drag-region className="flex justify-end">
              <Controls size={size} />
            </div>
            <div className="flex min-h-0 flex-1">{track && isMusic(track.videoId) && <LyricsPanel key={track.videoId} track={track} compact />}</div>
            <Progress bare="end" />
          </div>
        </div>
      )}
    </div>
  );
}
