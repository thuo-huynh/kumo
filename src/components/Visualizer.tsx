/** The full-screen visualizer. It asks the engine for a spectrum only while it can be seen. */
import { isTauri } from "@tauri-apps/api/core";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { useEffect, useMemo, useRef, useState, useSyncExternalStore, type CSSProperties } from "react";
import { useTranslation } from "react-i18next";
import CloseIcon from "../assets/icons/close.svg?react";
import { api } from "../lib/api";
import { createAurora } from "../lib/aurora";
import { findTheme, themeVariables } from "../lib/theme";
import { useNowTrack } from "../lib/useNowTrack";
import { BANDS, draw, follow, settled, silence, STYLES, type VisualizerStyle } from "../lib/visualizer";
import { useCast } from "../player/cast";
import { useRemoteOutput } from "../player/remote";
import { onSpectrum } from "../player/spectrum";
import { usePlayer } from "../player/store";
import { useActiveTheme, useSettings, useShown } from "../stores/settings";
import { Cover } from "./Cover";
import { Transport } from "./PlayerBar";
import { IconButton, Segmented } from "./ui";

const calm = () => window.matchMedia("(prefers-reduced-motion: reduce)");

function useReducedMotion() {
  return useSyncExternalStore(
    (changed) => {
      const query = calm();
      query.addEventListener("change", changed);
      return () => query.removeEventListener("change", changed);
    },
    () => calm().matches,
  );
}

function useHidden() {
  return useSyncExternalStore(
    (changed) => {
      document.addEventListener("visibilitychange", changed);
      return () => document.removeEventListener("visibilitychange", changed);
    },
    () => document.hidden,
  );
}

/** Fills the screen while open, and puts the window back as it was. */
function useFullscreen() {
  useEffect(() => {
    if (!isTauri()) return;
    const window = getCurrentWindow();
    const before = window.isFullscreen();
    void before.then(() => window.setFullscreen(true)).catch(() => {});
    return () => void before.then((was) => window.setFullscreen(was)).catch(() => {});
  }, []);
}

/** The Visualizer is a dark stage: a light Theme lends it the dark one the user chose. */
function useStage() {
  const active = useActiveTheme();
  const { themes, darkTheme, glow } = useSettings();
  const shown = useShown((s) => s.accent);
  return useMemo(() => {
    const light = active.base === "light";
    const theme = light ? findTheme({ themes }, darkTheme, "dark") : active;
    const { background, accent, glow2 } = theme.keys;
    return {
      night: background,
      accent: light ? accent : shown || accent,
      second: glow2,
      variables: light ? ({ ...themeVariables(theme, glow), color: "var(--k-fg-primary)", colorScheme: "dark" } as CSSProperties) : undefined,
    };
  }, [active, themes, darkTheme, glow, shown]);
}

/** What stands still for reduced motion. */
const STILL = Array.from({ length: BANDS }, (_, i) => 0.6 - i * 0.007 + 0.12 * Math.sin(i * 0.9));
/** Frames closer together than this are left out: a 164 Hz screen gets every second one. */
const FRAME_MS = 8;

const saved = () => STYLES.find((s) => s === localStorage.getItem("kumo-visualizer")) ?? "spectrum";

export function Visualizer({ onClose }: { onClose: () => void }) {
  const { t } = useTranslation();
  const track = useNowTrack();
  const [style, setStyle] = useState<VisualizerStyle>(saved);
  const native = useSettings((s) => s.audioEngine === "native");
  const playing = usePlayer((s) => s.status === "playing");
  const onPhone = useRemoteOutput((s) => s.name !== null);
  const casting = useCast((s) => s.name !== null);
  const away = onPhone || casting;
  const reduced = useReducedMotion();
  const hidden = useHidden();
  const canvas = useRef<HTMLCanvasElement>(null);
  const panel = useRef<HTMLDivElement>(null);
  const levels = useRef(silence());
  const clock = useRef(40);
  const stage = useStage();
  // A graphics driver that restarts takes the picture with it.
  const [lost, setLost] = useState(0);
  const moving = native && playing && !away && !reduced && !hidden;
  useFullscreen();

  useEffect(() => {
    const before = document.activeElement as HTMLElement | null;
    panel.current?.focus();
    return () => before?.focus();
  }, []);

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.key !== "Escape") return;
      // Now Playing, underneath, leaves this Escape alone.
      e.preventDefault();
      onClose();
    };
    window.addEventListener("keydown", onKey, true);
    return () => window.removeEventListener("keydown", onKey, true);
  }, [onClose]);

  // Draws while music moves it, then until everything has fallen. Nothing runs after that.
  useEffect(() => {
    const element = canvas.current;
    if (!element) return;
    const aurora = style === "aurora" ? createAurora(element) : null;
    const ctx = aurora ? null : element.getContext("2d");
    if (!aurora && !ctx) return;
    let heard: number[] = [];
    let frame = 0;
    let last = 0;
    if (reduced) {
      levels.current = silence();
      follow(levels.current, STILL, 10);
    }
    const paint = () => {
      const { clientWidth, clientHeight } = element;
      const scale = Math.min(window.devicePixelRatio || 1, 2);
      const [width, height] = [Math.round(clientWidth * scale), Math.round(clientHeight * scale)];
      const time = clock.current;
      if (aurora) return aurora.draw(levels.current, { width, height, night: stage.night, accent: stage.accent, glow: stage.second, time });
      if (element.width !== width) element.width = width;
      if (element.height !== height) element.height = height;
      draw(ctx!, style, levels.current, { width, height, color: stage.accent, second: stage.second, time });
    };
    const tick = (now: number) => {
      frame = requestAnimationFrame(tick);
      if (now - last < FRAME_MS) return;
      const dt = Math.min(0.1, (now - last) / 1000);
      last = now;
      follow(levels.current, heard, dt);
      // The louder, the faster it flows; it comes to rest with the music.
      const { bass, middle } = levels.current;
      clock.current += dt * (moving ? 0.6 + bass + middle : Math.min(1, bass * 3));
      paint();
      if (!moving && settled(levels.current)) cancelAnimationFrame(frame);
    };
    paint();
    if (!reduced && !hidden) {
      last = performance.now();
      frame = requestAnimationFrame(tick);
    }
    const off = onSpectrum((next) => void (heard = next));
    const resized = new ResizeObserver(paint);
    resized.observe(element);
    const onLost = (e: Event) => e.preventDefault();
    const onRestored = () => setLost((n) => n + 1);
    element.addEventListener("webglcontextlost", onLost);
    element.addEventListener("webglcontextrestored", onRestored);
    return () => {
      cancelAnimationFrame(frame);
      off();
      resized.disconnect();
      element.removeEventListener("webglcontextlost", onLost);
      element.removeEventListener("webglcontextrestored", onRestored);
      aurora?.dispose();
    };
  }, [style, reduced, hidden, moving, stage, lost]);

  useEffect(() => {
    if (!moving) return;
    api.engineVisualize(true).catch(() => {});
    return () => void api.engineVisualize(false).catch(() => {});
  }, [moving]);

  const note = !native ? "needsNative" : away ? "away" : reduced ? "reduced" : null;
  return (
    <div
      ref={panel}
      role="dialog"
      aria-label={t("visualizer.title")}
      tabIndex={-1}
      className="fixed inset-x-0 top-[50px] bottom-0 z-40 flex flex-col bg-bg-base px-7 pt-4 pb-6 outline-none"
      style={{ ...stage.variables, backgroundImage: "radial-gradient(1000px 760px at 92% -8%, var(--k-glow-1), transparent 74%)" }}
    >
      <div className="relative z-10 flex items-center justify-between gap-3">
        <Segmented
          label={t("visualizer.style")}
          value={style}
          options={STYLES.map((name) => [name, t(`visualizer.${name}`)] as const)}
          onChange={(name) => {
            localStorage.setItem("kumo-visualizer", name);
            setStyle(name);
          }}
        />
        <IconButton label={t("visualizer.close")} onClick={onClose}>
          <CloseIcon className="size-[18px]" />
        </IconButton>
      </div>
      {note && <p className="relative z-10 pt-4 text-center text-fg-secondary">{t(`visualizer.${note}`)}</p>}
      {/* The aurora fills the window. A canvas keeps the kind of drawing it began with, so each kind has its own. */}
      <div className="relative my-6 min-h-0 flex-1">
        {style !== "aurora" && <canvas key="flat" ref={canvas} aria-hidden className="absolute inset-0 size-full" />}
      </div>
      {style === "aurora" && <canvas key="aurora" ref={canvas} aria-hidden className="absolute inset-0 size-full" />}
      <div className="relative z-10 flex items-center gap-5">
        {track && <Cover url={track.thumbnailUrl} size={84} alt="" />}
        <div className="min-w-0 flex-1">
          <p className="truncate pb-1 font-display text-[clamp(26px,3vw,42px)] leading-tight font-extrabold tracking-[-0.03em]">
            {track?.title ?? t("player.empty")}
          </p>
          <p className="truncate text-[15px] text-fg-secondary">{track?.artists.join(", ")}</p>
        </div>
        <Transport size="large" />
      </div>
    </div>
  );
}
