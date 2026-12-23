import { useEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import PauseIcon from "../assets/icons/pause.svg?react";
import PlayIcon from "../assets/icons/play.svg?react";
import NextIcon from "../assets/icons/next.svg?react";
import PrevIcon from "../assets/icons/prev.svg?react";
import { primaryButton, secondaryButton } from "../components/ui";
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

const time = (sec: number) => `${Math.floor(sec / 60)}:${String(Math.floor(sec % 60)).padStart(2, "0")}`;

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
  return (
    <main className="mx-auto flex h-full max-w-md flex-col items-center gap-4 overflow-y-auto bg-bg-base p-6 text-fg-primary">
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
      {link !== "open" && (
        <p role="status" className="text-[13px] text-fg-secondary">
          {t(link === "lost" ? "remote.lost" : "remote.connecting")}
        </p>
      )}
      {track?.thumbnailUrl ? (
        <img
          src={track.thumbnailUrl}
          alt=""
          referrerPolicy="no-referrer"
          className="size-64 shrink-0 rounded-surface object-cover"
        />
      ) : (
        <div className="size-64 shrink-0 rounded-surface bg-bg-overlay" />
      )}
      <div className="w-full text-center">
        <h1 className="truncate font-display text-[22px] font-bold">{track?.title ?? t("player.empty")}</h1>
        <p className="truncate text-fg-secondary">{track?.artists.join(", ")}</p>
      </div>
      <div className="flex w-full items-center gap-2 font-mono text-[11px] text-fg-secondary">
        <span className="w-10 text-right">{time(Math.min(position, state?.durationSec ?? 0))}</span>
        <input
          type="range"
          aria-label={t("player.seek")}
          className="flex-1 accent-(--k-accent-base)"
          min={0}
          max={state?.durationSec || 1}
          value={position}
          disabled={!state?.durationSec}
          onChange={(e) => {
            setPosition(Number(e.target.value));
            command({ type: "seek", position: Number(e.target.value) });
          }}
        />
        <span className="w-10">{time(state?.durationSec ?? 0)}</span>
      </div>
      <div className="flex items-center gap-4">
        <button
          type="button"
          aria-label={t("player.previous")}
          className={secondaryButton}
          onClick={() => command({ type: "previous" })}
        >
          <PrevIcon className="size-5" />
        </button>
        <button
          type="button"
          aria-label={t(playing ? "player.pause" : "player.play")}
          className={`${primaryButton} h-14`}
          onClick={() => command({ type: playing ? "pause" : "play" })}
        >
          {playing ? <PauseIcon className="size-6" /> : <PlayIcon className="size-6" />}
        </button>
        <button
          type="button"
          aria-label={t("player.next")}
          className={secondaryButton}
          onClick={() => command({ type: "next" })}
        >
          <NextIcon className="size-5" />
        </button>
      </div>
      <input
        type="range"
        aria-label={t("player.volume")}
        className="w-48 accent-(--k-accent-base)"
        min={0}
        max={1}
        step={0.05}
        value={state?.muted ? 0 : (state?.volume ?? 1)}
        onChange={(e) => command({ type: "volume", volume: Number(e.target.value) })}
      />
      {blocked && output.here && (
        <button
          type="button"
          className={primaryButton}
          onClick={() => void audio.current!.play().then(() => setBlocked(false))}
        >
          {t("remote.tapToPlay")}
        </button>
      )}
      {output.elsewhere && <p className="text-[13px] text-fg-secondary">{t("remote.elsewhere")}</p>}
      <button
        type="button"
        className={secondaryButton}
        onClick={() => {
          // Loading inside the tap lets the phone play this element later.
          if (!output.here) audio.current!.load();
          say({ type: output.here ? "playThere" : "playHere" });
        }}
      >
        {t(output.here ? "remote.listenThere" : "remote.listenHere")}
      </button>
      {state && state.upNext.length > 0 && (
        <section className="w-full">
          <h2 className="mb-1 font-semibold">{t("remote.upNext")}</h2>
          {state.upNext.map((row) => (
            <button
              key={row.position}
              type="button"
              className="flex w-full flex-col rounded-control px-2 py-1 text-left hover:bg-overlay-hover"
              onClick={() => command({ type: "jump", position: row.position })}
            >
              <span className="w-full truncate">{row.title}</span>
              <span className="w-full truncate text-[13px] text-fg-secondary">{row.artists.join(", ")}</span>
            </button>
          ))}
        </section>
      )}
    </main>
  );
}
