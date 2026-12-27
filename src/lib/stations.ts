/** Stations: live radio of the internet. */
import { useEffect, useMemo } from "react";
import { create } from "zustand";
import { call, type ApiError, type Track } from "./api";
import i18n from "./i18n";
import { originOf } from "./origin";

export interface Station {
  id: string;
  name: string;
  url: string;
  /** Two letters, or nothing. */
  country: string;
  tags: string[];
  codec: string;
  bitrate: number;
  coverUrl: string | null;
}

export interface StationQuery {
  name?: string;
  tag?: string;
  country?: string;
  /** By how often it was opened lately, or by the votes given to it. */
  order?: "clicks" | "votes";
  page?: number;
}

export const stationsApi = {
  search: ({ name = "", tag = "", country = "", order = "clicks", page = 0 }: StationQuery) =>
    call<Station[]>("station_search", { name, tag, country, order, page }),
  countries: () => call<{ code: string; name: string }[]>("station_countries"),
  favourites: () => call<Station[]>("station_favourites"),
  save: (station: Station, saved: boolean) => call<void>("station_save", { station, saved }),
  onAir: (id: string) => call<string | null>("station_on_air", { id }),
};

export const isStation = (id = "") => originOf(id) === "radio";

export const stationTrack = (station: Station): Track => ({
  videoId: station.id,
  title: station.name,
  artists: station.tags.slice(0, 1),
  durationSec: 0,
  thumbnailUrl: station.coverUrl ?? undefined,
});

/** The song the Station playing now says is on the air. */
export const useOnAir = create(() => ({ id: "", title: "" }));

/** A Station as it is shown while it plays: the song first, then who sends it. */
export function shownTrack(track: Track | null, onAir = useOnAir.getState()): Track | null {
  if (!track || !onAir.title || onAir.id !== track.videoId) return track;
  return { ...track, title: onAir.title, artists: [track.title] };
}

export function useShownTrack(track: Track | null) {
  const onAir = useOnAir();
  return useMemo(() => shownTrack(track, onAir), [track, onAir]);
}

/** What to say when `track` would not play. */
export const failureText = (error: ApiError, track: Track | null) =>
  i18n.t(isStation(track?.videoId) && error.code !== "network" ? "stations.dead" : `error.${error.code}`);

const ASK_MS = 20_000;

/** Asks what is on the air while `id` plays and can be seen or shown by Windows. */
export function useAskOnAir(id: string | null) {
  useEffect(() => {
    if (!id) return;
    let on = true;
    let timer: ReturnType<typeof setTimeout>;
    const ask = async () => {
      const title = await stationsApi.onAir(id).catch(() => undefined);
      if (!on) return;
      // A failure says nothing about the song.
      if (title !== undefined) useOnAir.setState({ id, title: title ?? "" });
      timer = setTimeout(ask, ASK_MS);
    };
    void ask();
    return () => {
      on = false;
      clearTimeout(timer);
      useOnAir.setState({ id: "", title: "" });
    };
  }, [id]);
}
