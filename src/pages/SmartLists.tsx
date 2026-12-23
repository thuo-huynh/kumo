import { useQuery } from "@tanstack/react-query";
import { useTranslation } from "react-i18next";
import { Link, useParams } from "react-router";
import SparkleIcon from "../assets/icons/sparkle.svg?react";
import { CardBody, cardGrid } from "../components/Card";
import { ListArt } from "../components/ListArt";
import { Empty, ErrorState, Skeleton } from "../components/PageState";
import { PlayButtons, TrackList } from "../components/TrackList";
import { caps, ghostButton, PageTitle, secondaryButton, SectionTitle } from "../components/ui";
import { toApiError, type Track } from "../lib/api";
import { dataApi, type SmartList as List } from "../lib/data";
import { lengthOf } from "../lib/length";
import { useLibraryMutation } from "../lib/queries";
import { useCoverWash } from "../lib/useCoverColor";
import { useFilterKey, useListTitle, useSmartLists } from "../lib/useSmartLists";
import { toast } from "../stores/ui";

/** The two that change most often, each with half of the page's width. */
function Hero({ to, over, name, sub, tracks }: { to: string; over: string; name: string; sub?: string; tracks: Track[] }) {
  const wash = useCoverWash(tracks[0]?.thumbnailUrl);
  return (
    <Link
      to={to}
      className="group/card flex min-h-[190px] items-center gap-6 rounded-surface border border-hairline-control p-6 hover:bg-overlay-hover"
      style={wash ? { backgroundImage: `linear-gradient(120deg, ${wash}, transparent)` } : undefined}
    >
      <span className="w-[clamp(96px,11vw,142px)] shrink-0">
        {tracks.length ? (
          <ListArt tracks={tracks} />
        ) : (
          <span className="flex aspect-square items-center justify-center rounded-surface bg-accent text-accent-on">
            <SparkleIcon className="size-[36%]" />
          </span>
        )}
      </span>
      <span className="min-w-0">
        <span className={caps}>{over}</span>
        <span className="mt-1.5 block font-display text-[clamp(22px,2.2vw,30px)] leading-[1.1] font-extrabold tracking-[-0.035em] text-balance">{name}</span>
        {sub && <span className="mt-2 block text-[14px] text-fg-secondary">{sub}</span>}
      </span>
    </Link>
  );
}

function ListCard({ list, name }: { list: List; name: string }) {
  const { t } = useTranslation();
  return (
    <Link to={`/smart-lists/${list.id}`} className="group/card min-w-0">
      <CardBody title={name} sub={lengthOf(list.tracks, t)} art={<ListArt tracks={list.tracks} />} />
    </Link>
  );
}

export default function SmartLists() {
  const { t } = useTranslation();
  const title = useListTitle();
  const { data, error, refetch } = useSmartLists();
  if (error) return <ErrorState error={toApiError(error)} retry={() => void refetch()} />;
  const lists = data?.lists ?? [];
  const daylist = lists.find((l) => l.id === "daylist");
  const mine = lists.filter((l) => l.id === "dailyMix" || l.id === "monthFavourites" || l.id === "forgotten");
  const back = lists.filter((l) => l.id.startsWith("best"));
  const shelf = (heading: string, items: List[]) =>
    items.length > 0 && (
      <section aria-label={heading}>
        <SectionTitle>{heading}</SectionTitle>
        <div className={cardGrid}>
          {items.map((list) => (
            <ListCard key={list.id} list={list} name={title(list.id)} />
          ))}
        </div>
      </section>
    );
  return (
    <>
      <PageTitle meta={t("smartPage.about")}>{t("smartLists.title")}</PageTitle>
      {!data ? (
        <Skeleton cards />
      ) : !lists.length && !data.discovery ? (
        <Empty text={t("smartLists.empty")} />
      ) : (
        <>
          <div className="grid grid-cols-[repeat(auto-fit,minmax(min(100%,380px),1fr))] gap-5 empty:hidden">
            {daylist && (
              <Hero to="/smart-lists/daylist" over={t("smartPage.byHour")} name={title("daylist", daylist.part)} sub={lengthOf(daylist.tracks, t)} tracks={daylist.tracks} />
            )}
            {data.discovery && (
              <Hero to="/smart-lists/discovery" over={t("smartPage.catalog")} name={title("discovery")} sub={t("smartPage.discoveryHint")} tracks={[]} />
            )}
          </div>
          {shelf(t("smartPage.mine"), mine)}
          {shelf(t("smartPage.back"), back)}
        </>
      )}
    </>
  );
}

function Tracks({ name, tracks }: { name: string; tracks: Track[] }) {
  const { t, i18n } = useTranslation();
  const save = useLibraryMutation(
    (title: string) => dataApi.saveSmartList(title, tracks),
    (_, title) => toast(t("smartLists.saved", { name: title })),
  );
  return (
    <>
      <PageTitle meta={lengthOf(tracks, t)}>{name}</PageTitle>
      <div className="flex flex-wrap items-center gap-3">
        <PlayButtons tracks={tracks} />
        <button
          type="button"
          className={secondaryButton}
          disabled={!tracks.length || save.isPending}
          // Dated, so saving again next week does not look like the same one.
          onClick={() => save.mutate(`${name} · ${new Date().toLocaleDateString(i18n.language)}`)}
        >
          {t("smartLists.save")}
        </button>
        <Link to="/smart-lists" className={ghostButton}>
          {t("smartLists.back")}
        </Link>
      </div>
      <TrackList tracks={tracks} />
    </>
  );
}

function Discovery() {
  const { t } = useTranslation();
  const filter = useFilterKey();
  // Not tied to the history: every listen would ask the Catalog again.
  const { data, error, refetch } = useQuery({
    queryKey: ["discovery", filter],
    queryFn: dataApi.discovery,
    staleTime: 60 * 60 * 1000,
    retry: false,
  });
  if (error) return <ErrorState error={toApiError(error)} retry={() => void refetch()} />;
  if (!data) return <Skeleton />;
  if (!data.length) return <Empty text={t("smartLists.nothingNew")} />;
  return <Tracks name={t("smartLists.discovery")} tracks={data} />;
}

function Local({ id }: { id: string }) {
  const { t } = useTranslation();
  const title = useListTitle();
  const { data, error, refetch } = useSmartLists();
  if (error) return <ErrorState error={toApiError(error)} retry={() => void refetch()} />;
  if (!data) return <Skeleton />;
  const list: List | undefined = data.lists.find((m) => m.id === id);
  return list ? <Tracks name={title(list.id, list.part)} tracks={list.tracks} /> : <Empty text={t("smartLists.gone")} />;
}

export function SmartList() {
  const id = useParams().id!;
  return id === "discovery" ? <Discovery /> : <Local id={id} />;
}
