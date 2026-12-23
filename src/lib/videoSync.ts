/** What to do with the picture so that it follows the sound. The sound is never touched. */
export type Nudge = { seek: true } | { seek: false; rate: number };

/** Under this, lips and sound look together. */
const CLOSE = 0.04;
/** Past this, catching up by speed would take too long. */
const FAR = 1;
/** The most the picture is sped up or slowed down. */
const MOST = 0.1;

/** `drift` is how many seconds the picture is ahead of the sound; `speed` is the sound's own. */
export function follow(drift: number, speed = 1): Nudge {
  if (Math.abs(drift) > FAR) return { seek: true };
  if (Math.abs(drift) < CLOSE) return { seek: false, rate: speed };
  return { seek: false, rate: speed * (1 - Math.max(-MOST, Math.min(MOST, drift / 2))) };
}
