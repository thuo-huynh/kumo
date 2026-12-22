/** The engine's spectrum, on its way to whatever draws it. Nothing is kept. */
type Draw = (bands: number[]) => void;

const listeners = new Set<Draw>();

export function onSpectrum(draw: Draw) {
  listeners.add(draw);
  return () => void listeners.delete(draw);
}

export function emitSpectrum(bands: number[]) {
  for (const draw of listeners) draw(bands);
}
