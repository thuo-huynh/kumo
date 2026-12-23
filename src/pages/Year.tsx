import { useState } from "react";
import { useTranslation } from "react-i18next";
import { Link } from "react-router";
import DownloadIcon from "../assets/icons/download.svg?react";
import PlayIcon from "../assets/icons/play.svg?react";
import { CardBody, cardGrid } from "../components/Card";
import { Wash } from "../components/CollectionHeader";
import { Empty, ErrorState, Skeleton } from "../components/PageState";
import { Figures, Tops, useListeningTime } from "../components/Stats";
import { caps, primaryButton, secondaryButton, SectionTitle, select } from "../components/ui";
import { toApiError } from "../lib/api";
import { dataApi, type Stats } from "../lib/data";
import { useStats } from "../lib/useHistory";
import { yearCard } from "../lib/yearCard";
import { usePlayer } from "../player/store";
import { toast } from "../stores/ui";

function Report({ year, stats }: { year: number; stats: Stats }) {
  const { t, i18n } = useTranslation();
  const time = useListeningTime();
  const number = (n: number) => n.toLocaleString(i18n.language);
  const save = async () => {
    try {
      const card = await yearCard(stats, {
        title: `Kumo ${year}`,
        plays: t("stats.plays"),
        time: time(stats.listenedSec),
        listened: t("stats.time"),
        tracks: t("stats.tracks"),
        artists: t("stats.artists"),
      });
      toast(t("stats.saved", { path: await dataApi.saveYearCard(card) }));
    } catch (e) {
      toast(t(`error.${toApiError(e).code}`), "error");
    }
  };
  const top = stats.tracks[0];
  const shelf = (title: string, cards: { key: string; name: string; url?: string; plays: number; to?: string }[], kind: "album" | "artist") =>
    cards.length > 0 && (
      <section aria-label={title}>
        <SectionTitle>{title}</SectionTitle>
        <div className={cardGrid}>
          {cards.slice(0, 5).map((card) => {
            const body = <CardBody title={card.name} sub={t("stats.times", { count: card.plays })} url={card.url} kind={kind} />;
            return card.to ? (
              <Link key={card.key} to={card.to} className="group/card min-w-0">
                {body}
              </Link>
            ) : (
              <div key={card.key} className="min-w-0">
                {body}
              </div>
            );
          })}
        </div>
      </section>
    );
  return (
    <>
      {top && (
        <p className="-mt-3 max-w-2xl text-[18px] font-semibold text-balance">
          {t("yearPage.most", { title: top.track.title, artist: top.track.artists.join(", "), times: t("stats.times", { count: top.plays }) })}
        </p>
      )}
      <div className="flex flex-wrap gap-2.5">
        <button type="button" className={primaryButton} onClick={() => usePlayer.getState().playQueue(stats.tracks.map((x) => x.track))}>
          <PlayIcon className="size-4" />
          {t("yearPage.play")}
        </button>
        <button type="button" className={secondaryButton} onClick={() => void save()}>
          <DownloadIcon className="size-[18px]" />
          {t("stats.save")}
        </button>
      </div>
      <Figures
        figures={[
          { label: t("stats.time"), value: time(stats.listenedSec) },
          { label: t("stats.plays"), value: number(stats.plays) },
          { label: t("statsPage.differentTracks"), value: number(stats.differentTracks) },
          { label: t("statsPage.differentArtists"), value: number(stats.differentArtists) },
        ]}
      />
      {shelf(t("yearPage.artists"), stats.artists.map((a) => ({ key: a.name, name: a.name, url: a.thumbnailUrl, plays: a.plays, to: a.id && `/artist/${a.id}` })), "artist")}
      {shelf(
        t("yearPage.albums"),
        stats.albums.map((a, i) => ({ key: a.browseId ?? `${a.title}-${i}`, name: a.title, url: a.thumbnailUrl, plays: a.plays, to: a.browseId && `/album/${a.browseId}` })),
        "album",
      )}
      <Tops stats={{ ...stats, artists: [], albums: [] }} />
    </>
  );
}

export default function YearInReview() {
  const { t } = useTranslation();
  // All time, for the list of years there is anything in.
  const all = useStats(null, null).data;
  const [chosen, setChosen] = useState<number | null>(null);
  const years = all?.years ?? [];
  const year = chosen ?? years.at(-1) ?? new Date().getFullYear();
  const { data, error, refetch } = useStats(new Date(year, 0, 1).getTime(), new Date(year + 1, 0, 1).getTime());
  return (
    <>
      <Wash url={data?.tracks[0]?.track.thumbnailUrl} height={460} />
      <div className="flex flex-wrap items-end justify-between gap-4">
        <div>
          <p className={caps}>{t("stats.year")}</p>
          <h1 className="font-display text-[clamp(88px,14vw,180px)] leading-[.95] font-extrabold tracking-[-0.06em] text-accent">{year}</h1>
        </div>
        <div className="flex flex-wrap items-center gap-2.5">
          <select aria-label={t("stats.yearLabel")} value={year} onChange={(e) => setChosen(Number(e.target.value))} className={select}>
            {(years.length ? years : [year]).map((y) => (
              <option key={y} value={y}>
                {y}
              </option>
            ))}
          </select>
          <Link to="/stats" className={`${secondaryButton} !h-10`}>
            {t("stats.back")}
          </Link>
        </div>
      </div>
      {error ? (
        <ErrorState error={toApiError(error)} retry={() => void refetch()} />
      ) : !data ? (
        <Skeleton />
      ) : data.plays === 0 ? (
        <Empty text={t("stats.empty")} />
      ) : (
        <Report year={year} stats={data} />
      )}
    </>
  );
}
