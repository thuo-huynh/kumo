/** The full-screen visualizer. It asks the engine for a spectrum only while it can be seen. */
import { isTauri } from "@tauri-apps/api/core";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { useEffect, useRef, useState, useSyncExternalStore } from "react";
import { useTranslation } from "react-i18next";
import CloseIcon from "../assets/icons/close.svg?react";
import { api } from "../lib/api";
import { useNowTrack } from "../lib/useNowTrack";
import { draw, STYLES, type VisualizerStyle } from "../lib/visualizer";
import { useCast } from "../player/cast";
import { useRemoteOutput } from "../player/remote";
import { onSpectrum } from "../player/spectrum";
import { usePlayer } from "../player/store";
import { useSettings } from "../stores/settings";
import { IconButton } from "./ui";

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
  const bands = useRef<number[]>([]);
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

  // One frame per report: nothing runs while nothing arrives.
  useEffect(() => {
    const paint = () => {
      const element = canvas.current;
      const ctx = element?.getContext("2d");
      if (!element || !ctx) return;
      const { clientWidth: width, clientHeight: height } = element;
      if (element.width !== width) element.width = width;
      if (element.height !== height) element.height = height;
      const color = getComputedStyle(element).getPropertyValue("--k-accent-base").trim() || "#7cd4ff";
      // Without motion, a still shape.
      const shown = reduced ? Array.from({ length: 48 }, (_, i) => 0.45 - i * 0.006) : bands.current;
      draw(ctx, style, shown, { width, height, color, time: reduced ? 0 : performance.now() / 1000 });
    };
    paint();
    return onSpectrum((next) => {
      bands.current = next;
      paint();
    });
  }, [style, reduced]);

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
      className="fixed inset-0 z-40 flex flex-col bg-bg-base outline-none"
    >
      <div className="flex items-center justify-between gap-3 p-3">
        <fieldset className="flex gap-2">
          <legend className="sr-only">{t("visualizer.style")}</legend>
          {STYLES.map((name) => (
            <label
              key={name}
              className="flex h-9 items-center gap-2 rounded-control border border-hairline-control px-3 has-checked:border-accent has-checked:bg-accent-tint"
            >
              <input
                type="radio"
                name="visualizer"
                className="accent-(--k-accent-base)"
                checked={style === name}
                onChange={() => {
                  localStorage.setItem("kumo-visualizer", name);
                  setStyle(name);
                }}
              />
              {t(`visualizer.${name}`)}
            </label>
          ))}
        </fieldset>
        <IconButton label={t("visualizer.close")} onClick={onClose}>
          <CloseIcon className="size-4" />
        </IconButton>
      </div>
      {note && <p className="px-3 text-center text-[13px] text-fg-tertiary">{t(`visualizer.${note}`)}</p>}
      <canvas ref={canvas} aria-hidden className="min-h-0 w-full flex-1" />
      <p className="truncate p-6 text-center text-fg-secondary">
        {track ? `${track.title} — ${track.artists.join(", ")}` : t("player.empty")}
      </p>
    </div>
  );
}
