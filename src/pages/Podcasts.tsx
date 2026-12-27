import { useQuery } from "@tanstack/react-query";
import { useState } from "react";
import { useTranslation } from "react-i18next";
import { Link, useSearchParams } from "react-router";
import { AskedSection } from "../components/Asked";
import { CountrySelect } from "../components/CountrySelect";
import { Cover } from "../components/Cover";
import { Empty, ErrorState, Skeleton } from "../components/PageState";
import { ShowGrid, useOpenShow } from "../components/ShowGrid";
import { PartList } from "../components/Spoken";
import { PlayCircle } from "../components/TrackList";
import { formatTime } from "../lib/formatTime";
import { caps, PageTitle, SearchField, SectionTitle, smallButton } from "../components/ui";
import { toApiError } from "../lib/api";
import { countryNames, useCountry } from "../lib/country";
import { showsApi, useHeard, useShelf, type Part, type ShowKind } from "../lib/shows";
import { useCoverWash } from "../lib/useCoverColor";
import { usePlayer } from "../player/store";

/** What was being listened to, across the page. */
function GoOn({ part, kind }: { part: Part; kind: ShowKind }) {
  const { t } = useTranslation();
  const { track } = part;
  const heard = useHeard((s) => s[track.videoId]);
  const wash = useCoverWash(track.thumbnailUrl);
  const share = heard && track.durationSec ? Math.min(heard.positionSec / track.durationSec, 1) : 0;
  const left = track.durationSec && heard ? t("shows.left", { time: formatTime(Math.max(track.durationSec - heard.positionSec, 0)) }) : "";
  return (
    <section
      aria-label={t("showsPage.goingOn")}
      className="flex items-center gap-8 rounded-surface border border-hairline-control p-6 max-[1199px]:gap-5"
      style={wash ? { backgroundImage: `linear-gradient(120deg, ${wash}, transparent)` } : undefined}
    >
      <Cover url={track.thumbnailUrl} size={148} alt="" />
      <div className="min-w-0 flex-1">
        <p className={`truncate ${caps}`}>{[t("showsPage.goingOn"), track.album?.title].filter(Boolean).join(" · ")}</p>
        <h2 className="mt-2 line-clamp-2 font-display text-[clamp(22px,2.2vw,32px)] leading-[1.1] font-extrabold tracking-[-0.035em]">{track.title}</h2>
        <div className="mt-4 flex items-center gap-5">
          {/* A chapter goes on into the rest of its book, which its own page knows. */}
          <PlayCircle size={54} label={t("showsPage.goOn", { title: track.title })} onClick={() => usePlayer.getState().playQueue([track])} />
          <span aria-hidden className="h-0.5 min-w-0 flex-1 bg-hairline-control">
            <span className="block h-full bg-accent" style={{ width: `${share * 100}%` }} />
          </span>
          {left && <span className="text-[13px] whitespace-nowrap">{left}</span>}
          {track.album?.browseId && (
            <Link to={`/album/${track.album.browseId}`} className={smallButton}>
              {t(kind === "book" ? "showsPage.chapters" : "showsPage.episodes")}
            </Link>
          )}
        </div>
      </div>
    </section>
  );
}

/** What is followed, and what to go on with. */
export function ShelfView({ kind }: { kind: ShowKind }) {
  const { t } = useTranslation();
  const { data, error, refetch } = useShelf(kind);
  if (error) return <ErrorState error={toApiError(error)} retry={() => void refetch()} />;
  if (!data) return <Skeleton />;
  const [first, ...rest] = data.unfinished;
  const parts = { unfinished: rest.slice(0, 4), latest: data.latest.slice(0, 20) };
  return (
    <>
      {first && <GoOn part={first} kind={kind} />}
      {(["unfinished", "latest"] as const).map(
        (name) =>
          parts[name].length > 0 && (
            <section key={name} aria-label={t(`shows.${name}`)}>
              <SectionTitle>{t(`shows.${name}`)}</SectionTitle>
              <PartList parts={parts[name]} />
            </section>
          ),
      )}
      <section aria-label={t(kind === "book" ? "shows.yourBooks" : "shows.yourPodcasts")}>
        <SectionTitle>{t(kind === "book" ? "shows.yourBooks" : "shows.yourPodcasts")}</SectionTitle>
        {data.shows.length ? <ShowGrid shows={data.shows} /> : <Empty text={t(kind === "book" ? "shows.emptyBooks" : "shows.emptyPodcasts")} />}
      </section>
    </>
  );
}

/** Where to begin for who follows nothing yet. */
function Chart() {
  const { t, i18n } = useTranslation();
  const country = useCountry();
  const chart = useQuery({
    queryKey: ["shows", "chart", country],
    queryFn: () => showsApi.chart(country!),
    enabled: !!country,
    staleTime: 60 * 60 * 1000,
    retry: false,
  });
  const name = country ? countryNames(i18n.language)(country) : "";
  return (
    <AskedSection
      title={t("showsPage.popularPodcasts")}
      about={t("showsPage.appleChart", { country: name })}
      more={<CountrySelect />}
      asked={chart}
      cards
      missing={t("showsPage.noChart", { country: name })}
    >
      {(shows) => <ShowGrid shows={shows} />}
    </AskedSection>
  );
}

const isAddress = (text: string) => /^(https?|feed|itpc|podcast):\/\/\S+$/.test(text.trim());

export default function Podcasts() {
  const { t } = useTranslation();
  const [params, setParams] = useSearchParams();
  const query = params.get("q") ?? "";
  const [text, setText] = useState(query);
  const { open, opening } = useOpenShow();
  const found = useQuery({
    queryKey: ["shows", "search", query],
    queryFn: () => showsApi.searchPodcasts(query),
    enabled: query !== "",
    staleTime: 5 * 60 * 1000,
    retry: false,
  });
  return (
    <>
      <PageTitle
        actions={
          <form
            className="flex w-full max-w-md gap-2.5"
            onSubmit={(e) => {
              e.preventDefault();
              if (isAddress(text)) void open({ kind: "podcast", source: text.trim() });
              else setParams(text.trim() ? { q: text.trim() } : {});
            }}
          >
            <SearchField
              className="flex-1"
              aria-label={t("shows.search")}
              placeholder={t("shows.search")}
              value={text}
              onChange={(e) => {
                setText(e.target.value);
                if (!e.target.value) setParams({});
              }}
            />
            <button type="submit" className={`${smallButton} !h-10`} disabled={opening !== null}>
              {t(isAddress(text) ? "shows.openFeed" : "shows.find")}
            </button>
          </form>
        }
      >
        {t("shows.podcasts")}
      </PageTitle>
      {query === "" ? (
        <>
          <ShelfView kind="podcast" />
          <Chart />
        </>
      ) : found.isError ? (
        <ErrorState error={toApiError(found.error)} retry={() => void found.refetch()} />
      ) : !found.data ? (
        <Skeleton />
      ) : (
        <section aria-label={t("shows.results")}>
          <SectionTitle>{t("shows.results")}</SectionTitle>
          {found.data.length ? <ShowGrid shows={found.data} /> : <Empty text={t("shows.nothing")} />}
        </section>
      )}
    </>
  );
}
