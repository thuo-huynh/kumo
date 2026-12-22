/** Playback speed, as a factor; Settings keep it in percent. */
export const SPEEDS = [50, 75, 90, 100, 110, 125, 150, 175, 200];
export const speedOf = (percent: number) => (percent || 100) / 100;
