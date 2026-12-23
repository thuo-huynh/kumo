import type { TFunction } from "i18next";
import type { Track } from "./api";

/** `21 Tracks · 1 h 18 min`, without the time when it is not known. */
export function lengthOf(tracks: Track[], t: TFunction): string {
  const minutes = Math.round(tracks.reduce((sum, track) => sum + (track.durationSec || 0), 0) / 60);
  const [h, m] = [Math.floor(minutes / 60), minutes % 60];
  const time = h ? t("list.hours", { h, m }) : m ? t("list.minutes", { m }) : "";
  return [t("track.count", { count: tracks.length }), time].filter(Boolean).join(" · ");
}
