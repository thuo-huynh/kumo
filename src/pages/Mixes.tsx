import { useQuery } from "@tanstack/react-query";
import { useTranslation } from "react-i18next";
import { Link, useParams } from "react-router";
import SparkleIcon from "../assets/icons/sparkle.svg?react";
import { Empty, ErrorState, Skeleton } from "../components/PageState";
import { PlayButtons, TrackList } from "../components/TrackList";
import { PageTitle, secondaryButton } from "../components/ui";
import { toApiError, type Track } from "../lib/api";
import { useBlocks } from "../lib/blocks";
import { dataApi, type Mix as List } from "../lib/data";
import { useLibraryMutation } from "../lib/queries";
import { useHistoryQuery } from "../lib/useHistory";
import { useSettings } from "../stores/settings";
import { toast } from "../stores/ui";

/** Changes when what automatic lists leave out changes. */
function useFilterKey() {
  const blocks = useBlocks((s) => s.blocks);
  const explicit = useSettings((s) => s.skipExplicit);
  return `${explicit} ${blocks.map((b) => `${b.kind}:${b.id}`).join()}`;
}

const useMixes = () => {
  const filter = useFilterKey();
  return useHistoryQuery(["mixes", filter], dataApi.mixes);
};

function useTitle() {
  const { t } = useTranslation();
  return (id: string, part?: string | null) => {
    if (id.startsWith("best-")) return t("mixes.bestYear", { year: id.slice(5) });
    return t(`mixes.${id === "daylist" && part ? part : id}`);
  };
}

export default function Mixes() {
  const { t } = useTranslation();
  const title = useTitle();
  const { data, error, refetch } = useMixes();
  if (error) return <ErrorState error={toApiError(error)} retry={() => void refetch()} />;
  const cards = [
    ...(data?.mixes ?? []).map((m) => ({ id: m.id, name: title(m.id, m.part), count: m.tracks.length as number | null })),
    ...(data?.discovery ? [{ id: "discovery", name: title("discovery"), count: null }] : []),
  ];
  return (
    <>
      <PageTitle>{t("mixes.title")}</PageTitle>
      {!data ? (
        <Skeleton />
      ) : cards.length === 0 ? (
        <Empty text={t("mixes.empty")} />
      ) : (
        <ul className="mt-5 grid grid-cols-[repeat(auto-fill,minmax(14rem,1fr))] gap-3">
          {cards.map((card) => (
            <li key={card.id}>
              <Link
                to={`/mixes/${card.id}`}
                className="flex h-28 flex-col justify-between rounded-surface border border-hairline-subtle bg-bg-raised p-4 hover:bg-overlay-hover"
              >
                <SparkleIcon className="size-5 text-accent" />
                <span>
                  <span className="block font-semibold">{card.name}</span>
                  {card.count !== null && (
                    <span className="block text-[13px] text-fg-tertiary">{t("track.count", { count: card.count })}</span>
                  )}
                </span>
              </Link>
            </li>
          ))}
        </ul>
      )}
    </>
  );
}

function Tracks({ name, tracks }: { name: string; tracks: Track[] }) {
  const { t, i18n } = useTranslation();
  const save = useLibraryMutation(
    (title: string) => dataApi.saveMix(title, tracks),
    (_, title) => toast(t("mixes.saved", { name: title })),
  );
  return (
    <>
      <PageTitle>{name}</PageTitle>
      <div className="my-4 flex flex-wrap gap-2">
        <PlayButtons tracks={tracks} />
        <button
          type="button"
          className={secondaryButton}
          disabled={!tracks.length || save.isPending}
          // Dated, so saving again next week does not look like the same one.
          onClick={() => save.mutate(`${name} · ${new Date().toLocaleDateString(i18n.language)}`)}
        >
          {t("mixes.save")}
        </button>
        <Link to="/mixes" className={secondaryButton}>
          {t("mixes.back")}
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
  if (!data.length) return <Empty text={t("mixes.nothingNew")} />;
  return <Tracks name={t("mixes.discovery")} tracks={data} />;
}

function Local({ id }: { id: string }) {
  const { t } = useTranslation();
  const title = useTitle();
  const { data, error, refetch } = useMixes();
  if (error) return <ErrorState error={toApiError(error)} retry={() => void refetch()} />;
  if (!data) return <Skeleton />;
  const mix: List | undefined = data.mixes.find((m) => m.id === id);
  return mix ? <Tracks name={title(mix.id, mix.part)} tracks={mix.tracks} /> : <Empty text={t("mixes.gone")} />;
}

export function Mix() {
  const id = useParams().id!;
  return id === "discovery" ? <Discovery /> : <Local id={id} />;
}
