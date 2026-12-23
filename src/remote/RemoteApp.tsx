import { useEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import PauseIcon from "../assets/icons/pause.svg?react";
import PlayIcon from "../assets/icons/play.svg?react";
import NextIcon from "../assets/icons/next.svg?react";
import PrevIcon from "../assets/icons/prev.svg?react";
import LaptopIcon from "../assets/icons/laptop.svg?react";
import SpeakerIcon from "../assets/icons/speaker.svg?react";
import QuietIcon from "../assets/icons/volume-1.svg?react";
import LoudIcon from "../assets/icons/volume-3.svg?react";
import { caps, primaryButton, secondaryButton } from "../components/ui";
import { formatTime } from "../lib/formatTime";
import { accentVariables, applyVariables, shapeVariables, themeVariables } from "../lib/theme";
import type { PlayerCommand, Snapshot, ToPhone } from "./protocol";

export interface Socket {
  send(data: string): void;
  close(): void;
  onopen: (() => void) | null;
  onclose: (() => void) | null;
  onmessage: ((event: { data: string }) => void) | null;
}

const open = (): Socket => new WebSocket(`ws://${location.host}/ws`) as unknown as Socket;

const RETRY_MS = 2000;

/** Wears what the computer wears. */
function wear({ base, keys, glow, corners, accent }: NonNullable<Snapshot["theme"]>) {
  document.documentElement.dataset.theme = base;
  applyVariables({ ...themeVariables({ base, keys }, glow), ...shapeVariables({ corners, font: "" }), ...accentVariables(accent) });
}

export function RemoteApp({ connect = open }: { connect?: () => Socket }) {
  const { t, i18n } = useTranslation();
  const [state, setState] = useState<Snapshot | null>(null);
  const [output, setOutput] = useState({ here: false, elsewhere: false });
  const [link, setLink] = useState<"connecting" | "open" | "lost">("connecting");
  const [position, setPosition] = useState(0);
  const [blocked, setBlocked] = useState(false);
  const socket = useRef<Socket | null>(null);
  const audio = useRef<HTMLAudioElement>(null);
  /** The load the audio element holds, and a seek waiting for its metadata. */
  const loaded = useRef<{ id: number; seek: number } | null>(null);

  const say = (message: object) => socket.current?.send(JSON.stringify(message));
  const command = (command: PlayerCommand) => say({ type: "command", command });

  useEffect(() => {
    let retry: ReturnType<typeof setTimeout>;
    let gone = false;
    const receive = (message: ToPhone) => {
      const element = audio.current!;
      switch (message.type) {
        case "state":
          setState(message.state);
          setPosition(message.state.positionSec);
          if (message.state.theme) wear(message.state.theme);
          if (i18n.language !== message.state.language) void i18n.changeLanguage(message.state.language);
          break;
        case "output":
          setOutput(message);
          if (!message.here) {
            element.pause();
            element.removeAttribute("src");
            element.defaultPlaybackRate = element.playbackRate = 1;
            loaded.current = null;
            setBlocked(false);
          }
          break;
        case "load":
          loaded.current = { id: message.loadId, seek: 0 };
          element.src = message.url;
          element.load();
          break;
        case "play":
          element.play().then(
            () => setBlocked(false),
            (error: { name?: string }) => {
              // Phones only let a tap start sound.
              if (error?.name === "NotAllowedError") setBlocked(true);
            },
          );
          break;
        case "pause":
          element.pause();
          break;
        case "seek":
          if (element.readyState > 0) element.currentTime = message.position;
          else if (loaded.current) loaded.current.seek = message.position;
          break;
        case "volume":
          element.volume = message.volume;
          element.muted = message.muted;
          break;
        case "speed":
          // `load` puts the rate back to the default one. Pitch is preserved by default.
          element.defaultPlaybackRate = element.playbackRate = message.speed;
          break;
      }
    };
    const start = () => {
      const next = connect();
      socket.current = next;
      next.onopen = () => setLink("open");
      next.onmessage = (event) => receive(JSON.parse(event.data) as ToPhone);
      next.onclose = () => {
        if (gone) return;
        setLink("lost");
        retry = setTimeout(start, RETRY_MS);
      };
    };
    start();
    return () => {
      gone = true;
      clearTimeout(retry);
      socket.current?.close();
    };
  }, [connect, i18n]);

  // The computer reports the position now and then; count on from there while it plays.
  const ticking = state?.status === "playing";
  useEffect(() => {
    if (!ticking) return;
    const timer = setInterval(() => !document.hidden && setPosition((p) => p + 1), 1000);
    return () => clearInterval(timer);
  }, [ticking]);

  const report = (event: string) => () => {
    const element = audio.current!;
    if (!loaded.current) return;
    if (event === "loadedmetadata" && loaded.current.seek > 0) element.currentTime = loaded.current.seek;
    say({
      type: "audio",
      loadId: loaded.current.id,
      event,
      position: element.currentTime || 0,
      duration: Number.isFinite(element.duration) ? element.duration : 0,
    });
  };

  const playing = state?.status === "playing" || state?.status === "loading";
  const track = state?.track;
  const ring = "flex size-[50px] items-center justify-center rounded-full active:bg-overlay-pressed";
  const duration = state?.durationSec ?? 0;
  const volume = state?.muted ? 0 : (state?.volume ?? 1);
  return (
    <main
      className="mx-auto flex h-full max-w-md flex-col gap-5 overflow-y-auto text-fg-primary"
      style={{
        paddingTop: "max(20px, env(safe-area-inset-top))",
        paddingBottom: "max(24px, env(safe-area-inset-bottom))",
        paddingInline: "max(24px, env(safe-area-inset-left), env(safe-area-inset-right))",
      }}
    >
      <audio
        ref={audio}
        preload="auto"
        onTimeUpdate={report("timeupdate")}
        onLoadedMetadata={report("loadedmetadata")}
        onPlaying={report("playing")}
        onWaiting={report("waiting")}
        onEnded={report("ended")}
        onError={report("error")}
      />
      <p role="status" className={`flex min-h-6 items-center justify-center gap-2 text-center ${caps}`}>
        {link === "open" && !output.here && !output.elsewhere && <LaptopIcon aria-hidden className="size-4 shrink-0" />}
        {t(
          link !== "open"
            ? link === "lost"
              ? "remote.lost"
              : "remote.connecting"
            : output.here
              ? "phonePage.here"
              : output.elsewhere
                ? "remote.elsewhere"
                : "phonePage.there",
        )}
      </p>
      {track?.thumbnailUrl ? (
        <img
          src={track.thumbnailUrl}
          alt=""
          referrerPolicy="no-referrer"
          className="mx-auto aspect-square w-full max-w-[min(100%,46vh)] shrink-0 rounded-surface object-cover shadow-[0_24px_60px_rgba(0,0,0,.35)]"
        />
      ) : (
        <div className="mx-auto aspect-square w-full max-w-[min(100%,46vh)] shrink-0 rounded-surface bg-bg-overlay" />
      )}
      <div>
        <h1 className="line-clamp-2 font-display text-[30px] leading-[1.1] font-extrabold tracking-[-0.035em]">{track?.title ?? t("player.empty")}</h1>
        <p className="mt-1 truncate text-[17px] text-fg-secondary">{track?.artists.join(", ")}</p>
      </div>
      <div className="flex items-center gap-3 font-mono text-[13px]">
        <span className="w-12">{formatTime(Math.min(position, duration))}</span>
        <input
          type="range"
          aria-label={t("player.seek")}
          aria-valuetext={t("bar.position", { at: formatTime(position), end: formatTime(duration) })}
          className="phone-range min-w-0 flex-1"
          style={{ "--at": `${duration ? Math.min(position / duration, 1) * 100 : 0}%` } as React.CSSProperties}
          min={0}
          max={duration || 1}
          value={position}
          disabled={!duration}
          onChange={(e) => {
            setPosition(Number(e.target.value));
            command({ type: "seek", position: Number(e.target.value) });
          }}
        />
        <span className="w-12 text-right">{formatTime(duration)}</span>
      </div>
      <div className="flex items-center justify-center gap-7">
        <button type="button" aria-label={t("player.previous")} className={ring} onClick={() => command({ type: "previous" })}>
          <PrevIcon className="size-6" />
        </button>
        <button
          type="button"
          aria-label={t(playing ? "player.pause" : "player.play")}
          className="flex size-[76px] items-center justify-center rounded-full border border-fg-primary active:bg-overlay-pressed"
          onClick={() => command({ type: playing ? "pause" : "play" })}
        >
          {playing ? <PauseIcon className="size-7" /> : <PlayIcon className="size-7" />}
        </button>
        <button type="button" aria-label={t("player.next")} className={ring} onClick={() => command({ type: "next" })}>
          <NextIcon className="size-6" />
        </button>
      </div>
      <div className="flex items-center gap-3.5 text-fg-secondary">
        <QuietIcon aria-hidden className="size-5 shrink-0" />
        <input
          type="range"
          aria-label={t("player.volume")}
          className="phone-range min-w-0 flex-1"
          style={{ "--at": `${volume * 100}%` } as React.CSSProperties}
          min={0}
          max={1}
          step={0.05}
          value={volume}
          onChange={(e) => command({ type: "volume", volume: Number(e.target.value) })}
        />
        <LoudIcon aria-hidden className="size-5 shrink-0" />
      </div>
      {blocked && output.here && (
        <button type="button" className={`!h-12 ${primaryButton}`} onClick={() => void audio.current!.play().then(() => setBlocked(false))}>
          {t("remote.tapToPlay")}
        </button>
      )}
      <button
        type="button"
        className={`!h-12 ${secondaryButton}`}
        onClick={() => {
          // Loading inside the tap lets the phone play this element later.
          if (!output.here) audio.current!.load();
          say({ type: output.here ? "playThere" : "playHere" });
        }}
      >
        <SpeakerIcon aria-hidden className="size-[18px]" />
        {t(output.here ? "remote.listenThere" : "remote.listenHere")}
      </button>
      {state && state.upNext.length > 0 && (
        <section>
          <h2 className={`mb-2 border-b border-hairline-subtle pb-2.5 ${caps}`}>{t("remote.upNext")}</h2>
          {state.upNext.map((row) => (
            <button
              key={row.position}
              type="button"
              className="-mx-2 flex min-h-[58px] w-[calc(100%+16px)] flex-col justify-center rounded-surface px-2 text-left active:bg-overlay-pressed"
              onClick={() => command({ type: "jump", position: row.position })}
            >
              <span className="w-full truncate font-semibold">{row.title}</span>
              <span className="w-full truncate text-[14px] text-fg-secondary">{row.artists.join(", ")}</span>
            </button>
          ))}
        </section>
      )}
    </main>
  );
}
