import { useEffect, useRef } from "react";
import { listen, Travel } from "../lib/frames";
import { usePlayer } from "../player/store";
import { useSettings } from "../stores/settings";

/** One lap of the window, slow enough to stay calm. */
const LAP_MS = 24_000;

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
  const moves = useRef<Travel[]>([]);
  const run = useRef(playing);
  run.current = playing;
  const begins = useRef<number[]>([]);
  /** All four from where the first one is. */
  const go = useRef(() => {
    const lap = moves.current[0]?.at() ?? 0;
    moves.current.forEach((move, i) => move.go((lap - begins.current[i] + 1) % 1));
  });

  useEffect(() => {
    const calm = window.matchMedia("(prefers-reduced-motion: reduce)");
    const lay = () => {
      const done = moves.current[0]?.at() ?? 0;
      for (const move of moves.current) move.end();
      moves.current = [];
      const strips = [...(box.current?.children ?? [])] as HTMLElement[];
      if (calm.matches || !strips.length) return;
      const { innerWidth: width, innerHeight: height } = window;
      const { beam, sides } = legs(width, height);
      begins.current = sides.map((side) => side.begins);
      moves.current = strips.map((strip, i) => {
        const { to, share, begins } = sides[i];
        strip.style.width = `${i % 2 ? height : width}px`;
        const light = strip.firstElementChild as HTMLElement;
        light.style.width = `${beam}px`;
        const x = (head: number) => ({ transform: `translateX(${head - beam}px)` });
        const move = new Travel(light, [{ ...x(0), offset: 0 }, { ...x(to), offset: share }, { ...x(to), offset: 1 }], LAP_MS);
        move.stand((done - begins + 1) % 1);
        return move;
      });
      if (run.current) go.current();
    };
    lay();
    window.addEventListener("resize", lay);
    calm.addEventListener("change", lay);
    return () => {
      window.removeEventListener("resize", lay);
      calm.removeEventListener("change", lay);
      for (const move of moves.current) move.end();
      moves.current = [];
    };
  }, [on]);

  useEffect(() => {
    if (playing) {
      listen();
      go.current();
      return;
    }
    // It fades out first.
    const rest = setTimeout(() => moves.current.forEach((move) => move.stand()), 500);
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
