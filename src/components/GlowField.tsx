import { useEffect, useRef, useState } from "react";
import { clouds } from "../lib/clouds";
import { parse } from "../lib/color";
import { Drift } from "../lib/drift";
import { clampLap } from "../lib/glow";
import { lava, type LavaLook } from "../lib/lava";
import { useHidden, useReducedMotion } from "../lib/motion";
import { glowShare } from "../lib/theme";
import { usePlayer } from "../player/store";
import { useActiveTheme, useSettings } from "../stores/settings";

/**
 * The Theme's glows as blobs that travel around the window while music plays, behind everything in it.
 * It hides the still glows of the page. `covered` is when something lies over the whole window.
 */
export function GlowField({ covered }: { covered: boolean }) {
  const style = useSettings((s) => (s.glow === "off" ? "still" : s.glowMotion));
  const glow = useSettings((s) => s.glow);
  const lapSec = useSettings((s) => clampLap(s.glowLapSec));
  const { base, keys } = useActiveTheme();
  const playing = usePlayer((s) => s.status === "playing");
  const hidden = useHidden();
  const reduced = useReducedMotion();
  const box = useRef<HTMLDivElement>(null);
  const lap = useRef(0);
  lap.current = lapSec * 1000;
  const [drift] = useState(() => new Drift(() => lap.current));
  const look = useRef<LavaLook>(null!);
  look.current = { colors: [parse(keys.glow1), parse(keys.glow2)], share: glowShare(base, glow) };
  const held = covered || hidden || reduced;

  useEffect(() => {
    const element = box.current;
    if (!element) return;
    drift.use(style === "lava" ? lava(element, () => look.current) : clouds(element, () => lap.current));
    const resized = new ResizeObserver(() => drift.again());
    resized.observe(element);
    return () => {
      resized.disconnect();
      drift.use(null);
    };
  }, [drift, style]);

  // The clouds take their colours from the stylesheet; a canvas standing still has to be told.
  useEffect(() => {
    if (style === "lava") drift.again();
  }, [drift, style, base, glow, keys.glow1, keys.glow2]);

  useEffect(() => drift.again(), [drift, lapSec]);

  useEffect(() => drift.set(playing, held), [drift, playing, held]);

  if (style === "still") return null;
  return (
    <div
      ref={box}
      aria-hidden
      data-testid="glow"
      data-style={style}
      data-moving={playing && !held}
      className="pointer-events-none fixed inset-0 -z-10 overflow-hidden bg-bg-base"
    />
  );
}
