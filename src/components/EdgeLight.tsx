import { useEffect, useRef } from "react";
import { usePlayer } from "../player/store";
import { useSettings } from "../stores/settings";

/** One lap of the window, slow enough to stay calm. */
const LAP_MS = 24_000;
/** Steps a second: smooth for a soft beam, and a third of the frames a screen would draw. */
const FPS = 30;

interface Leg {
  /** Along this side, where the head of the light ends. */
  to: number;
  /** The part of a lap it takes, and when in the lap it begins. */
  share: number;
  begins: number;
}

/** The light as four strips, one a side, clockwise from the top left. Each passes through its side once a lap. */
export function legs(width: number, height: number): { beam: number; sides: Leg[] } {
  const lap = 2 * (width + height);
  const beam = Math.min(Math.max(lap * 0.12, 160), 480, lap * 0.4);
  let at = 0;
  const sides = [width, height, width, height].map((side) => {
    const leg = { to: side + beam, share: (side + beam) / lap, begins: at / lap };
    at += side;
    return leg;
  });
  return { beam, sides };
}

/** Each side lies flat along the top, then is turned into place. */
const PLACE = ["left-0 top-0", "left-full top-0 rotate-90", "left-full top-full rotate-180", "left-0 top-full -rotate-90"];

/** A soft light that travels around the window while music plays. Only `transform` moves (ADR-0004). */
export function EdgeLight() {
  const on = useSettings((s) => !s.edgeLightOff);
  const playing = usePlayer((s) => s.status === "playing");
  const box = useRef<HTMLDivElement>(null);
  const moves = useRef<Animation[]>([]);
  const run = useRef(playing);
  run.current = playing;

  useEffect(() => {
    const calm = window.matchMedia("(prefers-reduced-motion: reduce)");
    const lay = () => {
      const done = moves.current[0]?.currentTime;
      for (const move of moves.current) move.cancel();
      moves.current = [];
      const strips = [...(box.current?.children ?? [])] as HTMLElement[];
      if (calm.matches || !strips[0]?.animate) return;
      const { innerWidth: width, innerHeight: height } = window;
      const { beam, sides } = legs(width, height);
      moves.current = strips.map((strip, i) => {
        const { to, share, begins } = sides[i];
        strip.style.width = `${i % 2 ? height : width}px`;
        const light = strip.firstElementChild as HTMLElement;
        light.style.width = `${beam}px`;
        const x = (head: number) => ({ transform: `translateX(${head - beam}px)` });
        const move = light.animate([{ ...x(0), offset: 0 }, { ...x(to), offset: share }, { ...x(to), offset: 1 }], {
          duration: LAP_MS,
          iterations: Infinity,
          delay: (begins - 1) * LAP_MS,
          easing: `steps(${(LAP_MS / 1000) * FPS})`,
        });
        if (typeof done === "number") move.currentTime = done;
        if (!run.current) move.pause();
        return move;
      });
    };
    lay();
    window.addEventListener("resize", lay);
    calm.addEventListener("change", lay);
    return () => {
      window.removeEventListener("resize", lay);
      calm.removeEventListener("change", lay);
      for (const move of moves.current) move.cancel();
      moves.current = [];
    };
  }, [on]);

  useEffect(() => {
    if (playing) {
      for (const move of moves.current) move.play();
      return;
    }
    // It fades out first.
    const rest = setTimeout(() => moves.current.forEach((move) => move.pause()), 500);
    return () => clearTimeout(rest);
  }, [playing, on]);

  if (!on) return null;
  return (
    <div
      ref={box}
      aria-hidden
      data-testid="edge-light"
      data-playing={playing}
      className="pointer-events-none fixed inset-0 z-70 overflow-hidden opacity-0 transition-opacity duration-500 data-[playing=true]:opacity-100 motion-reduce:hidden"
    >
      {PLACE.map((place) => (
        <div key={place} className={`absolute h-2 w-0 origin-top-left overflow-hidden ${place}`}>
          <div className="edge-beam h-full" />
        </div>
      ))}
    </div>
  );
}
