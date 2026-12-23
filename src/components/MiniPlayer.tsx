import { isTauri } from "@tauri-apps/api/core";
import { getCurrentWindow, LogicalSize } from "@tauri-apps/api/window";
import { useEffect } from "react";
import { useTranslation } from "react-i18next";
import CloseIcon from "../assets/icons/expand.svg?react";
import { isMusic } from "../lib/origin";
import { useNowTrack } from "../lib/useNowTrack";
import { canWatch, useVideo } from "../lib/video";
import { useUi, type MiniSize } from "../stores/ui";
import { Cover } from "./Cover";
import { LyricsPanel } from "./Lyrics";
import { Progress, Transport } from "./PlayerBar";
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

/** A mode of the main window, so there is one Player and nothing to keep in sync. */
export function MiniPlayer({ size }: { size: MiniSize }) {
  const { t } = useTranslation();
  const track = useNowTrack();
  const watching = useVideo((s) => s.on) && !!track && canWatch(track);
  const names: [MiniSize, string][] = [
    ["strip", t("mini.strip")],
    ["square", t("mini.square")],
    ["wide", t("mini.wide")],
  ];
  return (
    <div role="region" aria-label={t("shortcuts.miniPlayer")} className="fixed inset-0 z-70 flex flex-col bg-bg-base">
      <div data-tauri-drag-region className="flex shrink-0 items-center justify-end gap-1 px-2 pt-1">
        {names.map(([name, label]) => (
          <button
            key={name}
            type="button"
            aria-pressed={size === name}
            className={`rounded-control px-2 text-[11px] ${size === name ? "text-accent" : "text-fg-secondary"}`}
            onClick={() => useUi.setState({ mini: name })}
          >
            {label}
          </button>
        ))}
        {track && size !== "strip" && <VideoButton track={track} />}
        <IconButton label={t("mini.full")} onClick={() => useUi.setState({ mini: null })}>
          <CloseIcon className="size-4" />
        </IconButton>
      </div>

      <div className="flex min-h-0 flex-1 gap-4 px-3 pb-2">
        <div
          data-tauri-drag-region
          className={`flex min-w-0 flex-1 items-center justify-center gap-2 ${size === "strip" ? "" : "flex-col"}`}
        >
          {track && (
            <div data-tauri-drag-region="deep" className="shrink-0">
              {size === "strip" ? (
                <Cover url={track.thumbnailUrl} size={56} alt={track.album?.title ?? track.title} />
              ) : (
                <Watch track={track} size={watching ? 296 : 200} small />
              )}
            </div>
          )}
          <div data-tauri-drag-region="deep" className={`min-w-0 ${size === "strip" ? "flex-1" : "max-w-full text-center"}`}>
            <div className="truncate font-semibold">{track?.title ?? t("player.empty")}</div>
            <div className="truncate text-[12px] text-fg-secondary">{track?.artists.join(", ")}</div>
          </div>
          <Transport />
          {size !== "strip" && <Progress />}
        </div>
        {size === "wide" && track && isMusic(track.videoId) && (
          <div className="flex w-1/2 min-w-0">
            <LyricsPanel key={track.videoId} track={track} karaoke={false} onKaraoke={() => {}} compact />
          </div>
        )}
      </div>
    </div>
  );
}
