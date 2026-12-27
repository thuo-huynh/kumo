import { keepPreviousData, useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { useState, type ReactNode } from "react";
import { useTranslation } from "react-i18next";
import { useSearchParams } from "react-router";
import HeartIcon from "../assets/icons/heart.svg?react";
import HeartFilledIcon from "../assets/icons/heart-filled.svg?react";
import PlayIcon from "../assets/icons/play.svg?react";
import { AskedSection, Pages } from "../components/Asked";
import { CountrySelect } from "../components/CountrySelect";
import { Cover } from "../components/Cover";
import { Empty, ErrorState, Skeleton } from "../components/PageState";
import { chip, IconButton, input, moreLink, PageTitle, SearchField, SectionTitle, select, smallButton } from "../components/ui";
import { toApiError } from "../lib/api";
import { countryNames, useCountry } from "../lib/country";
import { currentTrack } from "../lib/queue";
import { stationsApi, stationTrack, type Station, type StationQuery } from "../lib/stations";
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

/** As radio-browser tags them, and what they are called here. */
const GENRES: [tag: string, vi: string, en: string][] = [
  ["pop", "Pop", "Pop"],
  ["rock", "Rock", "Rock"],
  ["news", "Tin tức", "News"],
  ["jazz", "Jazz", "Jazz"],
  ["classical", "Cổ điển", "Classical"],
  ["lofi", "Lo-fi", "Lo-fi"],
  ["dance", "Dance", "Dance"],
  ["electronic", "Điện tử", "Electronic"],
  ["80s", "80s", "80s"],
  ["90s", "90s", "90s"],
  ["hip hop", "Hip hop", "Hip hop"],
  ["chillout", "Chillout", "Chillout"],
  ["ambient", "Ambient", "Ambient"],
  ["oldies", "Oldies", "Oldies"],
  ["talk", "Trò chuyện", "Talk"],
  ["metal", "Metal", "Metal"],
  ["blues", "Blues", "Blues"],
  ["soul", "Soul", "Soul"],
];
const SHORT = 10;
const LISTS = ["popular", "votes", "clicks"] as const;
type List = (typeof LISTS)[number];

const useStations = (query: StationQuery, enabled = true) =>
  useQuery({
    queryKey: ["stations", "search", query],
    queryFn: () => stationsApi.search(query),
    placeholderData: keepPreviousData,
    staleTime: 5 * 60 * 1000,
    enabled,
    retry: false,
  });

const queryOf = (list: List, country?: string): StationQuery =>
  list === "popular" ? { country: country ?? "", order: "clicks" } : { order: list };

/** The start of one list, with a way to all of it. */
function ListSection({ list, title, rows, more }: { list: List; title: string; rows: (stations: Station[]) => ReactNode; more: ReactNode }) {
  const country = useCountry();
  const found = useStations(queryOf(list, country), list !== "popular" || !!country);
  return (
    <AskedSection title={title} asked={found} more={more}>
      {(stations) => rows(stations.slice(0, SHORT))}
    </AskedSection>
  );
}

export default function Stations() {
  const { t, i18n } = useTranslation();
  // What is looked for is a place, so Back leaves a list for the overview.
  const [params, setParams] = useSearchParams();
  const [name, tag, country] = ["name", "tag", "country"].map((key) => params.get(key) ?? "");
  const list = LISTS.find((l) => l === params.get("list"));
  const page = Number(params.get("page") ?? 0);
  const [typed, setTyped] = useState({ name, tag });
  const chart = useCountry();
  const favourites = useQuery({ queryKey: FAVOURITES, queryFn: stationsApi.favourites });
  const countries = useQuery({ queryKey: ["stations", "countries"], queryFn: stationsApi.countries, staleTime: Infinity });
  const looking = !!(name || tag || country || list);
  const found = useStations(list ? { ...queryOf(list, chart), page } : { name, tag, country, page }, looking && (list !== "popular" || !!chart));
  const placeOf = countryNames(i18n.language);
  const saved = new Set(favourites.data?.map((s) => s.id));
  const rows = (stations: Station[]) => (
    <ul className="grid grid-cols-[repeat(auto-fill,minmax(min(100%,420px),1fr))] gap-x-11">
      {stations.map((s) => (
        <Row key={s.id} station={s} saved={saved.has(s.id)} place={placeOf(s.country)} />
      ))}
    </ul>
  );
  const change = (next: Record<string, string>) =>
    setParams(Object.fromEntries(Object.entries({ name, tag, country, page: "", ...next }).filter(([, value]) => value)));
  const titleOf = (of: List) => t(of === "popular" ? "stations.popularIn" : `stations.${of}`, { country: placeOf(chart ?? "") });
  const seeAll = (of: List) => (
    <button type="button" className={moreLink} aria-label={t("searchPage.allOf", { name: titleOf(of) })} onClick={() => setParams({ list: of })}>
      {t("artist.showAll")}
    </button>
  );
  const pickTag = (next: string) => {
    setTyped({ ...typed, tag: next });
    change({ tag: next });
  };
  return (
    <>
      <PageTitle meta={t("showsPage.radioBrowser")}>{t("stations.title")}</PageTitle>
      <form
        className="flex flex-wrap gap-2.5"
        onSubmit={(e) => {
          e.preventDefault();
          change({ name: typed.name.trim(), tag: typed.tag.trim().toLowerCase() });
        }}
      >
        <SearchField className="w-72" aria-label={t("stations.search")} placeholder={t("stations.search")} value={typed.name} onChange={(e) => setTyped({ ...typed, name: e.target.value })} />
        <input aria-label={t("stations.tag")} placeholder={t("stations.tag")} className={`${input} w-56`} value={typed.tag} onChange={(e) => setTyped({ ...typed, tag: e.target.value })} />
        <select aria-label={t("stations.country")} className={select} value={country} onChange={(e) => change({ country: e.target.value })}>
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
      <div role="group" aria-label={t("stations.genres")} className="-mt-4 flex flex-wrap gap-2">
        {GENRES.map(([value, vi, en]) => (
          <button key={value} type="button" aria-pressed={tag === value} className={chip} onClick={() => pickTag(tag === value ? "" : value)}>
            {i18n.language === "vi" ? vi : en}
          </button>
        ))}
      </div>
      {looking ? (
        <section aria-label={list ? titleOf(list) : t("shows.results")}>
          <SectionTitle
            more={
              <button
                type="button"
                className={moreLink}
                onClick={() => {
                  setTyped({ name: "", tag: "" });
                  setParams({});
                }}
              >
                {t("stations.overview")}
              </button>
            }
          >
            {list ? titleOf(list) : t("shows.results")}
          </SectionTitle>
          {found.isError ? (
            <ErrorState error={toApiError(found.error)} retry={() => void found.refetch()} />
          ) : !found.data ? (
            <Skeleton />
          ) : (
            <>
              {found.data.length ? rows(found.data) : <Empty text={t("shows.nothing")} />}
              <Pages
                page={page}
                last={!found.data.length}
                busy={found.isFetching}
                turn={(by) => setParams((before) => new URLSearchParams({ ...Object.fromEntries(before), page: String(page + by) }))}
              />
            </>
          )}
        </section>
      ) : (
        <>
          <section aria-label={t("stations.favourites")}>
            <SectionTitle>{t("stations.favourites")}</SectionTitle>
            {/* One line, so the popular ones stay in view. */}
            {favourites.data?.length ? rows(favourites.data) : <p className="text-fg-secondary">{t("stations.emptyFavourites")}</p>}
          </section>
          {LISTS.map((of) => (
            <ListSection
              key={of}
              list={of}
              title={titleOf(of)}
              rows={rows}
              more={
                <span className="flex shrink-0 items-center gap-4">
                  {of === "popular" && <CountrySelect />}
                  {seeAll(of)}
                </span>
              }
            />
          ))}
        </>
      )}
    </>
  );
}
