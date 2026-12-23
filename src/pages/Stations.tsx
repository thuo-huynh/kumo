import { keepPreviousData, useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { useState } from "react";
import { useTranslation } from "react-i18next";
import HeartIcon from "../assets/icons/heart.svg?react";
import HeartFilledIcon from "../assets/icons/heart-filled.svg?react";
import PlayIcon from "../assets/icons/play.svg?react";
import { Cover } from "../components/Cover";
import { Empty, ErrorState, Skeleton } from "../components/PageState";
import { IconButton, input, PageTitle, SearchField, SectionTitle, select, smallButton } from "../components/ui";
import { toApiError } from "../lib/api";
import { currentTrack } from "../lib/queue";
import { stationsApi, stationTrack, type Station } from "../lib/stations";
import { usePlayer } from "../player/store";
import { toast } from "../stores/ui";

const FAVOURITES = ["stations", "favourites"];

function Row({ station, saved, place }: { station: Station; saved: boolean; place: string }) {
  const { t } = useTranslation();
  const client = useQueryClient();
  const playing = usePlayer((s) => currentTrack(s.queue)?.videoId === station.id);
  const save = useMutation({
    mutationFn: () => stationsApi.save(station, !saved),
    onSuccess: () => client.invalidateQueries({ queryKey: FAVOURITES }),
    onError: (error) => toast(t(`error.${toApiError(error).code}`), "error"),
  });
  const about = [place, ...station.tags];
  const codec = [station.codec, station.bitrate > 0 && station.bitrate].filter(Boolean).join(" ");
  return (
    <li className={`group flex h-[76px] items-center gap-2 rounded-surface border-b border-hairline-subtle px-2 hover:bg-overlay-hover ${playing ? "bg-accent-tint" : ""}`}>
      <button
        type="button"
        aria-label={t("track.play", { title: station.name })}
        className="flex min-w-0 flex-1 items-center gap-4 text-left"
        onClick={() => usePlayer.getState().playQueue([stationTrack(station)])}
      >
        <Cover url={station.coverUrl ?? undefined} size={52} alt="" />
        <span className="min-w-0 flex-1">
          <span className={`block truncate font-semibold ${playing ? "text-accent" : ""}`}>{station.name}</span>
          <span className="block truncate text-[13px] text-fg-secondary">{about.filter(Boolean).join(" · ")}</span>
        </span>
        {codec && <span className="shrink-0 rounded-surface border border-hairline-control px-2 py-0.5 font-mono text-[11px] text-fg-secondary uppercase">{codec}</span>}
        <PlayIcon aria-hidden className="mx-1.5 size-4 shrink-0 text-fg-secondary group-hover:text-fg-primary" />
      </button>
      <IconButton
        label={t(saved ? "stations.remove" : "stations.add", { name: station.name })}
        active={saved}
        disabled={save.isPending}
        onClick={() => save.mutate()}
      >
        {saved ? <HeartFilledIcon className="size-[18px]" /> : <HeartIcon className="size-[18px]" />}
      </IconButton>
    </li>
  );
}

export default function Stations() {
  const { t, i18n } = useTranslation();
  const [typed, setTyped] = useState({ name: "", tag: "" });
  const [wanted, setWanted] = useState({ name: "", tag: "", country: "", page: 0 });
  const { name, tag, country, page } = wanted;
  const favourites = useQuery({ queryKey: FAVOURITES, queryFn: stationsApi.favourites });
  const countries = useQuery({ queryKey: ["stations", "countries"], queryFn: stationsApi.countries, staleTime: Infinity });
  const found = useQuery({
    queryKey: ["stations", "search", name, tag, country, page],
    queryFn: () => stationsApi.search(name, tag, country, page),
    placeholderData: keepPreviousData,
    retry: false,
  });
  const looking = !!(name || tag || country);
  const names = new Intl.DisplayNames([i18n.language], { type: "region", fallback: "code" });
  const placeOf = (code: string) => (/^[A-Z]{2}$/.test(code) ? names.of(code)! : code);
  const saved = new Set(favourites.data?.map((s) => s.id));
  const rows = (stations: Station[]) => (
    <ul className="grid grid-cols-[repeat(auto-fill,minmax(min(100%,420px),1fr))] gap-x-11">
      {stations.map((s) => (
        <Row key={s.id} station={s} saved={saved.has(s.id)} place={placeOf(s.country)} />
      ))}
    </ul>
  );
  const turn = (by: number) => setWanted({ ...wanted, page: page + by });
  return (
    <>
      <PageTitle meta={t("showsPage.radioBrowser")}>{t("stations.title")}</PageTitle>
      <form
        className="flex flex-wrap gap-2.5"
        onSubmit={(e) => {
          e.preventDefault();
          setWanted({ ...wanted, name: typed.name.trim(), tag: typed.tag.trim().toLowerCase(), page: 0 });
        }}
      >
        <SearchField className="w-72" aria-label={t("stations.search")} placeholder={t("stations.search")} value={typed.name} onChange={(e) => setTyped({ ...typed, name: e.target.value })} />
        <input aria-label={t("stations.tag")} placeholder={t("stations.tag")} className={`${input} w-56`} value={typed.tag} onChange={(e) => setTyped({ ...typed, tag: e.target.value })} />
        <select aria-label={t("stations.country")} className={select} value={country} onChange={(e) => setWanted({ ...wanted, country: e.target.value, page: 0 })}>
          <option value="">{`${t("stations.country")}: ${t("shows.any")}`}</option>
          {countries.data
            ?.map(({ code }) => [code, placeOf(code)] as const)
            .sort((a, b) => a[1].localeCompare(b[1], i18n.language))
            .map(([code, label]) => (
              <option key={code} value={code}>
                {label}
              </option>
            ))}
        </select>
        <button type="submit" className={`${smallButton} !h-10`}>
          {t("shows.find")}
        </button>
      </form>
      {!looking && (
        <section aria-label={t("stations.favourites")}>
          <SectionTitle>{t("stations.favourites")}</SectionTitle>
          {favourites.data?.length ? rows(favourites.data) : <Empty text={t("stations.emptyFavourites")} />}
        </section>
      )}
      <section aria-label={t(looking ? "shows.results" : "stations.popular")}>
        <SectionTitle>{t(looking ? "shows.results" : "stations.popular")}</SectionTitle>
        {found.isError ? (
          <ErrorState error={toApiError(found.error)} retry={() => void found.refetch()} />
        ) : !found.data ? (
          <Skeleton />
        ) : (
          <>
            {found.data.length ? rows(found.data) : <Empty text={t("shows.nothing")} />}
            <div className="mt-6 flex gap-2">
              <button
                type="button"
                className={smallButton}
                disabled={page === 0 || found.isFetching}
                onClick={() => turn(-1)}
              >
                {t("shows.previous")}
              </button>
              <button
                type="button"
                className={smallButton}
                disabled={!found.data.length || found.isFetching}
                onClick={() => turn(1)}
              >
                {t("shows.next")}
              </button>
            </div>
          </>
        )}
      </section>
    </>
  );
}
