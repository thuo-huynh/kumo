import { useEffect, useRef, useState } from "react";
import { clouds } from "../lib/clouds";
import { Drift } from "../lib/drift";
import { useHidden, useReducedMotion } from "../lib/motion";
import { usePlayer } from "../player/store";
import { useSettings } from "../stores/settings";

/**
 * The Theme's glows as blobs that travel around the window while music plays, behind everything in it.
 * It hides the still glows of the page. `covered` is when something lies over the whole window.
 */
export function GlowField({ covered }: { covered: boolean }) {
  const style = useSettings((s) => (s.glow === "off" ? "still" : s.glowMotion));
  const playing = usePlayer((s) => s.status === "playing");
  const hidden = useHidden();
  const reduced = useReducedMotion();
  const box = useRef<HTMLDivElement>(null);
  const [drift] = useState(() => new Drift());
  const held = covered || hidden || reduced;

  useEffect(() => {
    const element = box.current;
    if (!element) return;
    drift.use(clouds(element));
    const resized = new ResizeObserver(() => drift.again());
    resized.observe(element);
    return () => {
      resized.disconnect();
      drift.use(null);
    };
  }, [drift, style]);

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
