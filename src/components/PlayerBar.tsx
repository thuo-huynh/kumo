import { useEffect, useRef, useState, type FunctionComponent, type SVGProps, type WheelEvent } from "react";
import { useTranslation } from "react-i18next";
import { Link } from "react-router";
import ExpandIcon from "../assets/icons/expand.svg?react";
import LyricsIcon from "../assets/icons/lyrics.svg?react";
import MiniIcon from "../assets/icons/mini-player.svg?react";
import MuteIcon from "../assets/icons/mute.svg?react";
import NextIcon from "../assets/icons/next.svg?react";
import PauseIcon from "../assets/icons/pause.svg?react";
import PlayIcon from "../assets/icons/play.svg?react";
import PrevIcon from "../assets/icons/prev.svg?react";
import QueueIcon from "../assets/icons/queue.svg?react";
import RepeatOneIcon from "../assets/icons/repeat-one.svg?react";
import RepeatIcon from "../assets/icons/repeat.svg?react";
import ShuffleIcon from "../assets/icons/shuffle.svg?react";
import JamIcon from "../assets/icons/users.svg?react";
import VolumeIcon from "../assets/icons/volume-2.svg?react";
import { listen, Travel } from "../lib/frames";
import { useReducedMotion } from "../lib/motion";
import { isMusic } from "../lib/origin";
import { useLiked } from "../lib/queries";
import { failureText, isStation } from "../lib/stations";
import { useNowTrack } from "../lib/useNowTrack";
import { useVideo } from "../lib/video";
import { useJam } from "../player/jamState";
import { usePlayer, useProgress } from "../player/store";
import { useSettings } from "../stores/settings";
import { useUi } from "../stores/ui";
import { CastButton } from "./Cast";
import { CodecBadge } from "./CodecBadge";
import { Cover } from "./Cover";
import { LikeButton } from "./TrackList";
import { formatTime } from "../lib/formatTime";
import { trackContext } from "./TrackMenu";
import { IconButton, Slider, smallButton, Tip } from "./ui";

/** A sine of 26 px a wave and 3 px either way, longer than any seek bar gets. */
const WAVE_PX = 26;
const WAVES = 100;
const WAVE = `M0 8${`q${WAVE_PX / 4} -6 ${WAVE_PX / 2} 0t${WAVE_PX / 2} 0`.repeat(WAVES)}`;

/** One wave length. */
const WAVE_MS = 1900;

/** What a slider shows of its value: a wave or a line, then a thin line for the rest. A moving wave lies flat while nothing plays. */
function Track({ percent, look }: { percent: number; look: "wave" | "still" | "line" }) {
  const playing = usePlayer((s) => s.status === "playing");
  const flat = look === "line" || (look === "wave" && !playing);
  const wave = useRef<SVGSVGElement>(null);
  const flow = useRef<Travel>(null);
  const reduced = useReducedMotion();
  const flows = look === "wave" && !reduced;
  useEffect(() => {
    if (!flows || !wave.current) return;
    const move = new Travel(wave.current, [{ transform: `translateX(-${WAVE_PX}px)` }, { transform: "translateX(0)" }], WAVE_MS);
    flow.current = move;
    return () => move.end();
  }, [flows]);
  useEffect(() => {
    if (!flows) return;
    listen();
    if (playing) flow.current?.go();
    else flow.current?.stand();
  }, [flows, playing]);
  return (
    <span aria-hidden className="relative h-4 grow">
      <span className="absolute inset-y-0 left-0 overflow-hidden text-accent-line" style={{ width: `${percent}%` }}>
        {look !== "line" && (
          <span data-testid="wave" data-flat={flat} className="absolute inset-0 transition-transform duration-400 data-[flat=true]:scale-y-0 motion-reduce:transition-none">
            <svg
              ref={wave}
              width={WAVE_PX * WAVES}
              height="16"
              viewBox={`0 0 ${WAVE_PX * WAVES} 16`}
              fill="none"
              className="absolute top-0 left-0 max-w-none"
            >
              <path d={WAVE} stroke="currentColor" strokeWidth="2.25" />
            </svg>
          </span>
        )}
        <span className={`absolute inset-x-0 top-[7px] h-[2.5px] bg-current transition-opacity duration-400 ${flat ? "" : "opacity-0"}`} />
      </span>
      <span className="absolute top-[7px] right-0 h-0.5 bg-hairline-control" style={{ left: `${percent}%` }} />
    </span>
  );
}

/** Up or right is forward, as with the arrow keys. */
const wheelSteps = (e: WheelEvent) => -Math.sign(e.deltaY || -e.deltaX);
const SEEK_STEP = 5;

/** The only part that re-renders every second. */
export function Progress({ bare }: { /** The bar alone, for small windows: `end` keeps only how long it is. */ bare?: "end" | "both" }) {
  const { t } = useTranslation();
  // Whole seconds: each redraw costs a full frame, and the engine ticks four times a second.
  const positionSec = useProgress((s) => Math.floor(s.positionSec));
  const durationSec = useProgress((s) => s.durationSec);
  const look = useSettings((s) => s.seekStyle);
  const [drag, setDrag] = useState<number | null>(null);
  const shown = Math.min(drag ?? positionSec, durationSec || Infinity);
  const live = useNowTrack();
  // Without an end there is nothing to move along.
  if (isStation(live?.videoId)) {
    return (
      <div className="flex h-[18px] w-full items-center gap-3.5 font-mono text-[11px] tracking-[0.14em] text-accent uppercase">
        <Track percent={100} look={look} />
        {t("stations.live")}
      </div>
    );
  }
  const seek = (sec: number) => usePlayer.getState().seek(Math.min(Math.max(sec, 0), durationSec));
  const time = "font-mono text-[11px] text-fg-secondary";
  return (
    <div
      className="flex w-full items-center gap-3.5"
      onWheel={(e) => {
        if (durationSec) seek(useProgress.getState().positionSec + wheelSteps(e) * SEEK_STEP);
      }}
    >
      {!bare && <span className={time}>{formatTime(shown)}</span>}
      <Slider
        label={t("player.seek")}
        text={t("bar.position", { at: formatTime(shown), end: formatTime(durationSec) })}
        value={shown}
        max={durationSec || 1}
        step={Math.max((durationSec || 1) / 200, 0.01)}
        disabled={!durationSec}
        onChange={setDrag}
        onCommit={(v) => {
          usePlayer.getState().seek(v);
          setDrag(null);
        }}
        className="flex-1"
      >
        <Track percent={durationSec ? (shown / durationSec) * 100 : 0} look={look} />
      </Slider>
      {bare !== "both" && <span className={time}>{formatTime(durationSec)}</span>}
    </div>
  );
}

const REPEAT = { off: "player.repeatOff", all: "player.repeatAll", one: "player.repeatOne" } as const;

type Size = "bar" | "large" | "small";

export function PlayPause({ size = "bar" }: { size?: Size }) {
  const { t } = useTranslation();
  const track = useNowTrack();
  const playing = usePlayer((s) => s.status === "playing" || s.status === "loading");
  const [Icon, name] = playing ? ([PauseIcon, "player.pause"] as const) : ([PlayIcon, "player.play"] as const);
  return (
    <Tip label={t(name)}>
      <button
        type="button"
        aria-label={t(name)}
        className={`flex shrink-0 items-center justify-center rounded-full border-[1.5px] border-fg-primary transition-[scale,color,border-color,background-color] hover:border-accent hover:bg-accent-tint hover:text-accent active:scale-[.96] disabled:opacity-40 ${
          { large: "size-[72px]", bar: "size-[42px]", small: "size-[42px]" }[size]
        }`}
        disabled={!track}
        onClick={usePlayer.getState().toggle}
      >
        <Icon className={size === "large" ? "size-7" : "size-5"} />
      </button>
    </Tip>
  );
}

export function Transport({ size = "bar", short }: { size?: Size; /** Without Shuffle and Repeat. */ short?: boolean }) {
  const { t } = useTranslation();
  const track = useNowTrack();
  const shuffle = usePlayer((s) => s.queue.shuffle);
  const repeat = usePlayer((s) => s.queue.repeat);
  const player = usePlayer.getState();
  const Repeat = repeat === "one" ? RepeatOneIcon : RepeatIcon;
  const icon = size === "large" ? "size-[22px]" : "size-[19px]";
  const button = size === "large" ? "!size-11" : size === "small" ? "!size-9" : "";
  return (
    <div className={`flex items-center ${size === "large" ? "gap-[18px]" : size === "small" ? "gap-1" : "gap-3"}`}>
      {!short && (
        <IconButton label={t("player.shuffle")} active={shuffle} className={button} onClick={player.toggleShuffle}>
          <ShuffleIcon className={icon} />
        </IconButton>
      )}
      <IconButton label={t("player.previous")} className={`text-fg-primary ${button}`} disabled={!track} onClick={player.previous}>
        <PrevIcon className={icon} />
      </IconButton>
      <PlayPause size={size} />
      <IconButton label={t("player.next")} className={`text-fg-primary ${button}`} disabled={!track} onClick={player.next}>
        <NextIcon className={icon} />
      </IconButton>
      {!short && (
        <IconButton label={t(REPEAT[repeat])} active={repeat !== "off"} className={button} onClick={player.cycleRepeat}>
          <Repeat className={icon} />
        </IconButton>
      )}
    </div>
  );
}

const VOLUME_STEP = 0.05;
/** How far to drag for the whole range. */
const KNOB_DRAG_PX = 160;
/** The knob turns through 270°, from bottom left over the top to bottom right. */
const point = (part: number, radius: number) => {
  const angle = ((135 + part * 270) * Math.PI) / 180;
  return `${(22 + radius * Math.cos(angle)).toFixed(2)} ${(22 + radius * Math.sin(angle)).toFixed(2)}`;
};

function Knob({ volume }: { volume: number }) {
  const { t } = useTranslation();
  const from = useRef<{ y: number; x: number; volume: number } | null>(null);
  const { setVolume } = usePlayer.getState();
  const percent = Math.round(volume * 100);
  const keys: Record<string, number> = {
    ArrowUp: volume + VOLUME_STEP,
    ArrowRight: volume + VOLUME_STEP,
    ArrowDown: volume - VOLUME_STEP,
    ArrowLeft: volume - VOLUME_STEP,
    PageUp: volume + 0.2,
    PageDown: volume - 0.2,
    Home: 0,
    End: 1,
  };
  return (
    <div
      role="slider"
      tabIndex={0}
      aria-label={t("player.volume")}
      aria-valuemin={0}
      aria-valuemax={100}
      aria-valuenow={percent}
      aria-valuetext={`${percent}%`}
      className="absolute inset-0 cursor-ns-resize touch-none rounded-full text-accent-line hover:bg-overlay-hover"
      onKeyDown={(e) => {
        if (!(e.key in keys)) return;
        e.preventDefault();
        setVolume(keys[e.key]);
      }}
      onPointerDown={(e) => {
        e.currentTarget.setPointerCapture(e.pointerId);
        from.current = { x: e.clientX, y: e.clientY, volume };
      }}
      onPointerMove={(e) => {
        const start = from.current;
        if (start) setVolume(start.volume + (start.y - e.clientY + e.clientX - start.x) / KNOB_DRAG_PX);
      }}
      onLostPointerCapture={() => (from.current = null)}
    >
      <svg aria-hidden viewBox="0 0 44 44" fill="none" className="size-full">
        <circle cx="22" cy="22" r="20" className="stroke-hairline-control" strokeWidth="1.25" />
        {volume > 0 && (
          <path d={`M${point(0, 17)}A17 17 0 ${volume > 2 / 3 ? 1 : 0} 1 ${point(volume, 17)}`} stroke="currentColor" strokeOpacity="0.55" strokeWidth="1.75" />
        )}
        <path d={`M${point(volume, 6)}L${point(volume, 18)}`} stroke="currentColor" strokeWidth="2.75" strokeLinecap="round" />
      </svg>
    </div>
  );
}

function Volume() {
  const { t } = useTranslation();
  const volume = usePlayer((s) => (s.muted ? 0 : s.volume));
  const muted = usePlayer((s) => s.muted);
  const knob = useSettings((s) => s.volumeStyle === "knob");
  const { setVolume, toggleMute } = usePlayer.getState();
  const Icon = muted ? MuteIcon : VolumeIcon;
  const onWheel = (e: WheelEvent) => setVolume(volume + wheelSteps(e) * VOLUME_STEP);
  const label = t(muted ? "player.unmute" : "player.mute");
  if (knob)
    return (
      <div className="relative mx-1.5 size-10 shrink-0" onWheel={onWheel}>
        <Knob volume={volume} />
        <Tip label={label}>
          <button
            type="button"
            aria-label={label}
            className="absolute inset-0 m-auto flex size-[22px] items-center justify-center rounded-full text-fg-secondary hover:text-fg-primary"
            onClick={toggleMute}
          >
            {/* The pointer says how loud it is; the sign shows only when there is no sound. */}
            {muted && <Icon className="size-3.5" />}
          </button>
        </Tip>
      </div>
    );
  return (
    <div className="flex shrink-0 items-center gap-1 pr-2" onWheel={onWheel}>
      <IconButton label={label} onClick={toggleMute}>
        <Icon className="size-[19px]" />
      </IconButton>
      <Slider
        label={t("player.volume")}
        text={`${Math.round(volume * 100)}%`}
        value={volume}
        max={1}
        step={VOLUME_STEP}
        onChange={setVolume}
        className="w-[84px]"
      />
    </div>
  );
}

function BarButton({ label, icon: Icon, active, onClick }: { label: string; icon: FunctionComponent<SVGProps<SVGSVGElement>>; active?: boolean; onClick: () => void }) {
  return (
    <IconButton label={label} active={active} onClick={onClick}>
      <Icon className="size-[19px]" />
    </IconButton>
  );
}

export function PlayerBar() {
  const { t } = useTranslation();
  const track = useNowTrack();
  const status = usePlayer((s) => s.status);
  const error = usePlayer((s) => s.error);
  const queueOpen = useUi((s) => s.queueOpen);
  const inJam = useJam((s) => s.role !== null);
  const liked = useLiked().data?.some((x) => x.videoId === track?.videoId) ?? false;
  const player = usePlayer.getState();
  const open = () => useUi.setState({ nowPlaying: true });

  return (
    <footer
      aria-label={t("bar.player")}
      className="grid h-[84px] shrink-0 grid-cols-[minmax(0,1fr)_minmax(0,560px)_minmax(0,1fr)] items-center gap-5 border-t border-hairline-subtle px-5 max-[1199px]:grid-cols-[minmax(0,1fr)_minmax(280px,1.3fr)_auto] max-[1199px]:gap-4 max-[819px]:grid-cols-[auto_minmax(0,1fr)_auto]"
    >
      <div className="flex min-w-0 items-center gap-3.5" {...(track && trackContext(track))}>
        {track ? (
          <Tip label={t("nowPlaying.open")}>
            <button type="button" aria-label={t("nowPlaying.open")} className="shrink-0 rounded-surface hover:opacity-85" onClick={open}>
              <Cover key={track.videoId} className="arrive" url={track.thumbnailUrl} size={52} alt={track.album?.title ?? track.title} />
            </button>
          </Tip>
        ) : (
          <div className="size-[52px] shrink-0 rounded-surface bg-overlay-hover" />
        )}
        {/* Under 820 px (a large UI scale on a small window) the cover alone says what plays. */}
        <div key={track?.videoId} className={`arrive min-w-0 ${status === "error" ? "max-[819px]:max-w-32" : "max-[819px]:hidden"}`}>
          <div className="truncate text-[14px] leading-[1.35] font-semibold">{track?.title ?? t("player.empty")}</div>
          {status === "error" && error ? (
            <div role="alert" className="truncate text-[13px] text-status-error">
              {failureText(error, track)}
            </div>
          ) : (
            <div className="truncate text-[13px] leading-[1.35] text-fg-secondary">
              {status === "loading" ? (
                t("player.loading")
              ) : track?.artistId ? (
                <Link to={`/artist/${track.artistId}`} className="hover:underline">
                  {track.artists.join(", ")}
                </Link>
              ) : (
                track?.artists.join(", ") || "—"
              )}
            </div>
          )}
        </div>
        {status === "error" ? (
          <button type="button" className={smallButton} onClick={player.retry}>
            {t("player.retry")}
          </button>
        ) : (
          track && isMusic(track.videoId) && (
            <span className="flex max-[819px]:hidden">
              <LikeButton track={track} liked={liked} />
            </span>
          )
        )}
      </div>

      <div className="flex min-w-0 flex-col items-center gap-1 max-[819px]:[&>div]:gap-0 max-[819px]:[&_.font-mono]:hidden">
        <Transport />
        <Progress />
      </div>

      <div className="flex min-w-0 items-center justify-end">
        <span className="mr-2 max-[1359px]:hidden">
          <CodecBadge />
        </span>
        <BarButton label={t("bar.jam")} icon={JamIcon} active={inJam} onClick={() => useUi.setState({ jam: true })} />
        <BarButton
          label={t("bar.lyrics")}
          icon={LyricsIcon}
          onClick={() => {
            useVideo.setState({ on: false });
            useUi.setState({ nowPlaying: true, nowTab: "lyrics" });
          }}
        />
        <BarButton label={t("player.queue")} icon={QueueIcon} active={queueOpen} onClick={() => useUi.setState({ queueOpen: !queueOpen })} />
        <CastButton />
        <Volume />
        <BarButton label={t("bar.mini")} icon={MiniIcon} onClick={() => useUi.setState({ mini: "strip" })} />
        <BarButton label={t("bar.expand")} icon={ExpandIcon} onClick={open} />
      </div>
    </footer>
  );
}
