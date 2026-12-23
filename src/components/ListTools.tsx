import { useMemo, useState } from "react";
import { useTranslation } from "react-i18next";
import type { Track } from "../lib/api";
import { Pick, SearchField } from "./ui";

const KEYS = {
  title: (track: Track) => track.title,
  artist: (track: Track) => track.artists.join(", "),
  album: (track: Track) => track.album?.title ?? "",
  duration: (track: Track) => track.durationSec,
};
type Sort = "own" | keyof typeof KEYS;

/** Filters and sorts a list on screen only; its own order stays as it is. */
export function useArranged(tracks: Track[]) {
  const [text, setText] = useState("");
  const [sort, setSort] = useState<Sort>("own");
  const shown = useMemo(() => {
    const wanted = text.trim().toLocaleLowerCase();
    const found = wanted
      ? tracks.filter((x) => [x.title, ...x.artists, x.album?.title].join(" ").toLocaleLowerCase().includes(wanted))
      : tracks;
    if (sort === "own") return found;
    const key = KEYS[sort];
    return found.toSorted((a, b) => {
      const [x, y] = [key(a), key(b)];
      return typeof x === "number" ? x - (y as number) : x.localeCompare(y as string);
    });
  }, [tracks, text, sort]);
  return { shown, text, setText, sort, setSort, changed: text.trim() !== "" || sort !== "own" };
}

export function ListTools({ arranged }: { arranged: ReturnType<typeof useArranged> }) {
  const { t } = useTranslation();
  const { text, setText, sort, setSort } = arranged;
  return (
    <div className="-mb-4 flex flex-wrap items-center justify-end gap-3">
      <Pick label={t("library.sort")} value={sort} onChange={(e) => setSort(e.target.value as Sort)}>
        {(["own", "title", "artist", "album", "duration"] as const).map((name) => (
          <option key={name} value={name}>
            {t(`list.sort_${name}`)}
          </option>
        ))}
      </Pick>
      <SearchField className="w-64" aria-label={t("list.search")} placeholder={t("list.search")} value={text} onChange={(e) => setText(e.target.value)} />
    </div>
  );
}
