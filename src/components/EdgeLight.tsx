import { useEffect, useRef } from "react";
import { onFrame } from "../lib/frames";
import { useReducedMotion } from "../lib/motion";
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
  const reduced = useReducedMotion();
  const box = useRef<HTMLDivElement>(null);
  /** How much of the lap is done. */
  const lap = useRef(0);
  const place = useRef(() => {});
  /** For music that goes on before the light has faded out. */
  const halt = useRef(() => {});

  useEffect(() => {
    const strips = [...(box.current?.children ?? [])] as HTMLElement[];
    const lights = strips.map((strip) => strip.firstElementChild as HTMLElement);
    const lay = () => {
      const { innerWidth: width, innerHeight: height } = window;
      const { beam, sides } = legs(width, height);
      strips.forEach((strip, i) => (strip.style.width = `${i % 2 ? height : width}px`));
      for (const light of lights) light.style.width = `${beam}px`;
      place.current = () =>
        lights.forEach((light, i) => {
          const { to, share, begins } = sides[i];
          const done = Math.min(1, ((lap.current - begins + 1) % 1) / share);
          light.style.transform = `translateX(${done * to - beam}px)`;
        });
      place.current();
    };
    lay();
    window.addEventListener("resize", lay);
    return () => window.removeEventListener("resize", lay);
  }, [on]);

  const moves = on && !reduced;
  useEffect(() => {
    if (!moves || !playing) return;
    halt.current();
    const stop = onFrame((ms) => {
      lap.current = (lap.current + ms / LAP_MS) % 1;
      place.current();
    });
    halt.current = stop;
    // It fades out first.
    return () => void setTimeout(stop, 500);
  }, [playing, moves]);

  // Nothing is left to fade once it is off.
  useEffect(() => () => halt.current(), [moves]);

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
