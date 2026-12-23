/** Every listen, day by day. Pages of it load as the list is scrolled. */
import { useInfiniteQuery } from "@tanstack/react-query";
import { useDeferredValue, useEffect, useMemo, useState } from "react";
import { useTranslation } from "react-i18next";
import LockIcon from "../assets/icons/lock.svg?react";
import PlayIcon from "../assets/icons/play.svg?react";
import TrashIcon from "../assets/icons/trash.svg?react";
import { Cover } from "../components/Cover";
import { usePrivateSession } from "../components/History";
import { Empty, ErrorState, Skeleton } from "../components/PageState";
import { LikeButton, PlayingMark } from "../components/TrackList";
import { formatTime } from "../lib/formatTime";
import { trackContext, TrackMenu } from "../components/TrackMenu";
import { caps, Confirm, PageTitle, SearchField, secondaryButton, select } from "../components/ui";
import { VirtualList } from "../components/VirtualList";
import { toApiError } from "../lib/api";
import { dataApi, HISTORY_CHANGED, type Heard, type HistorySource } from "../lib/data";
import { lengthOf } from "../lib/length";
import { isMusic } from "../lib/origin";
import { useLiked } from "../lib/queries";
import { currentTrack } from "../lib/queue";
import { useFail } from "../lib/useFail";
import { useHistoryChanges } from "../lib/useHistory";
import { usePlayer } from "../player/store";
import { toast } from "../stores/ui";

/** As many as Rust gives at once; fewer means there are no more. */
const PAGE = 100;
const ROW = 60;

interface Day {
  key: string;
  at: number;
  heard: Heard[];
}
type Line = { day: Day; at: number };

function byDay(all: Heard[]): Day[] {
  const days: Day[] = [];
  for (const heard of all) {
    const key = new Date(heard.startedAt).toDateString();
    if (days.at(-1)?.key !== key) days.push({ key, at: heard.startedAt, heard: [] });
    days.at(-1)!.heard.push(heard);
  }
  return days;
}

function useDayName() {
  const { t, i18n } = useTranslation();
  return (at: number) => {
    const day = new Date(at);
    const ago = (days: number) => {
      const then = new Date();
      then.setDate(then.getDate() - days);
      return then.toDateString() === day.toDateString();
    };
    if (ago(0)) return t("historyPage.today");
    if (ago(1)) return t("historyPage.yesterday");
    return day.toLocaleDateString(i18n.language, { weekday: "long", day: "numeric", month: "long", year: "numeric" });
  };
}

/** Asks for the next page once it comes into the list. */
function More({ load }: { load: () => void }) {
  const { t } = useTranslation();
  // Once for each page: this row leaves the list when the page is there.
  useEffect(load, []);
  return <p className={`flex h-full items-center ${caps}`}>{t("state.loading")}</p>;
}

function Row({ line: { day, at }, liked, playing }: { line: Line; liked: boolean; playing: boolean }) {
  const { t, i18n } = useTranslation();
  const { track, startedAt } = day.heard[at];
  const play = () => usePlayer.getState().playQueue(day.heard.map((h) => h.track), at);
  return (
    <div
      data-testid="heard-row"
      {...trackContext(track)}
      onClick={play}
      className={`group history-cols -mx-3 h-full rounded-surface px-3 hover:bg-overlay-hover ${playing ? "bg-accent-tint" : ""}`}
    >
      <button
        type="button"
        aria-label={t("track.play", { title: track.title })}
        className="flex h-9 w-9 items-center font-mono text-[13px] text-fg-secondary"
        onClick={(e) => {
          e.stopPropagation();
          play();
        }}
      >
        <span className="group-focus-within:hidden group-hover:hidden">{playing ? <PlayingMark /> : String(at + 1).padStart(2, "0")}</span>
        <PlayIcon className="hidden size-4 text-fg-primary group-focus-within:block group-hover:block" />
      </button>
      <div className="flex min-w-0 items-center gap-3.5">
        <Cover url={track.thumbnailUrl} size={44} alt="" />
        <div className="min-w-0">
          <div className={`truncate leading-[1.35] font-semibold ${playing ? "text-accent" : ""}`}>{track.title}</div>
          <div className="truncate text-[14px] leading-[1.35] text-fg-secondary">{track.artists.join(", ")}</div>
        </div>
      </div>
      <div className="history-album truncate text-[14px] text-fg-secondary">{track.album?.title}</div>
      <time dateTime={new Date(startedAt).toISOString()} className="font-mono text-[13px] text-fg-secondary">
        {new Date(startedAt).toLocaleTimeString(i18n.language, { hour: "2-digit", minute: "2-digit" })}
      </time>
      <div className="flex items-center justify-end" onClick={(e) => e.stopPropagation()}>
        {isMusic(track.videoId) && <LikeButton track={track} liked={liked} />}
        <span className="w-14 text-right font-mono text-[13px] text-fg-secondary">{track.durationSec ? formatTime(track.durationSec) : ""}</span>
        <TrackMenu track={track} />
      </div>
    </div>
  );
}

function Heading({ day }: { day: Day }) {
  const { t } = useTranslation();
  const name = useDayName();
  return (
    <div className="flex h-full items-end gap-3 border-b border-hairline-subtle pb-2.5">
      <h2 className="truncate font-display text-[22px] leading-tight font-bold tracking-[-0.02em]">{name(day.at)}</h2>
      <span className={`mb-0.5 shrink-0 ${caps}`}>{lengthOf(day.heard.map((h) => h.track), t)}</span>
    </div>
  );
}

function List({ query, source }: { query: string; source: HistorySource | null }) {
  const { t } = useTranslation();
  useHistoryChanges();
  const { data, error, refetch, hasNextPage, fetchNextPage } = useInfiniteQuery({
    queryKey: ["library", "history", "page", query, source],
    queryFn: ({ pageParam }) => dataApi.historyPage({ before: pageParam, query, source }),
    initialPageParam: null as [number, string] | null,
    getNextPageParam: (page) => {
      const last = page.at(-1);
      return page.length < PAGE || !last ? undefined : ([last.startedAt, last.track.videoId] as [number, string]);
    },
    refetchOnMount: "always",
  });
  const liked = new Set(useLiked().data?.map((x) => x.videoId));
  const playingId = usePlayer((s) => currentTrack(s.queue)?.videoId);
  const lines = useMemo(
    () => byDay(data?.pages.flat() ?? []).flatMap((day) => [{ day, at: -1 }, ...day.heard.map((_, at) => ({ day, at }))]),
    [data],
  );
  if (error) return <ErrorState error={toApiError(error)} retry={() => void refetch()} />;
  if (!data) return <Skeleton />;
  if (!lines.length) return <Empty text={t(query || source ? "historyPage.nothing" : "historyPage.empty")} />;
  return (
    <VirtualList
      count={lines.length + (hasNextPage ? 1 : 0)}
      rowHeight={ROW}
      row={(index) => {
        const line = lines[index];
        if (!line) return <More key={lines.length} load={() => void fetchNextPage()} />;
        if (line.at < 0) return <Heading day={line.day} />;
        const { videoId } = line.day.heard[line.at].track;
        return <Row line={line} liked={liked.has(videoId)} playing={videoId === playingId} />;
      }}
    />
  );
}

export default function History() {
  const { t } = useTranslation();
  const [text, setText] = useState("");
  const [source, setSource] = useState<HistorySource | "">("");
  const [asking, setAsking] = useState(false);
  const query = useDeferredValue(text.trim());
  const { on, set } = usePrivateSession();
  const fail = useFail();
  const clear = () =>
    dataApi.clearHistory(null, null).then(() => {
      window.dispatchEvent(new Event(HISTORY_CHANGED));
      toast(t("history.deleted"));
    }, fail);
  return (
    <>
      <PageTitle
        actions={
          <div className="flex flex-wrap gap-2.5">
            <button type="button" aria-pressed={on} className={secondaryButton} onClick={() => set(!on)}>
              <LockIcon className="size-[18px]" />
              {t("history.private")}
            </button>
            <button type="button" className={secondaryButton} onClick={() => setAsking(true)}>
              <TrashIcon className="size-[18px]" />
              {t("history.deleteTitle")}
            </button>
          </div>
        }
      >
        {t("history.title")}
      </PageTitle>
      <div className="-mb-6 flex flex-wrap items-center justify-between gap-3">
        <SearchField className="w-80" aria-label={t("historyPage.filter")} placeholder={t("historyPage.filter")} value={text} onChange={(e) => setText(e.target.value)} />
        <select aria-label={t("historyPage.source")} className={select} value={source} onChange={(e) => setSource(e.target.value as HistorySource | "")}>
          <option value="">{t("historyPage.anySource")}</option>
          {(["youtube", "local", "imported"] as const).map((name) => (
            <option key={name} value={name}>
              {t(`historyPage.${name}`)}
            </option>
          ))}
        </select>
      </div>
      <List query={query} source={source || null} />
      <Confirm
        open={asking}
        title={t("history.confirmAll")}
        body={t("library.deleteBody")}
        action={t("library.delete")}
        onClose={() => setAsking(false)}
        onConfirm={() => void clear()}
      />
    </>
  );
}
