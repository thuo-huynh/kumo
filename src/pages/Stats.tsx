import { useState } from "react";
import { useTranslation } from "react-i18next";
import { Link } from "react-router";
import ClockIcon from "../assets/icons/clock.svg?react";
import ShareIcon from "../assets/icons/share.svg?react";
import SparkleIcon from "../assets/icons/sparkle.svg?react";
import UsersIcon from "../assets/icons/users.svg?react";
import { Empty, ErrorState, Skeleton } from "../components/PageState";
import { Figures, Heatmap, Listened, Tops, useListeningTime } from "../components/Stats";
import { PageTitle, primaryButton, secondaryButton, Segmented, smallButton } from "../components/ui";
import { toApiError } from "../lib/api";
import { dataApi, type Stats } from "../lib/data";
import { columnsOf, daysIn, RANGES, rangeStart, type Range } from "../lib/statsRange";
import { useFail } from "../lib/useFail";
import { useStats } from "../lib/useHistory";
import { toast } from "../stores/ui";

function Report({ stats, range }: { stats: Stats; range: Range }) {
  const { t, i18n } = useTranslation();
  const time = useListeningTime();
  const number = (n: number) => n.toLocaleString(i18n.language);
  const { longest, from, to } = stats.streaks;
  const day = (date: string) => new Date(`${date}T00:00`).toLocaleDateString(i18n.language, { day: "numeric", month: "numeric" });
  return (
    <>
      <Listened columns={columnsOf(range, stats, i18n.language)} />
      <Figures
        figures={[
          { label: t("statsPage.perDay"), value: time(stats.listenedSec / daysIn(range, stats)) },
          { label: t("statsPage.differentTracks"), value: number(stats.differentTracks) },
          { label: t("statsPage.differentArtists"), value: number(stats.differentArtists) },
          {
            label: t("statsPage.streak"),
            value: t("statsPage.days", { count: longest }),
            about: from && to ? t("statsPage.fromTo", { from: day(from), to: day(to) }) : undefined,
          },
        ]}
      />
      <Tops stats={stats} />
      <Heatmap values={stats.heatmap} />
    </>
  );
}

export default function Statistics() {
  const { t, i18n } = useTranslation();
  const [range, setRange] = useState<Range>("week");
  const [saving, setSaving] = useState(false);
  const fail = useFail();
  const time = useListeningTime();
  const start = rangeStart(range);
  const { data, error, refetch } = useStats(start, null);
  const save = () => {
    setSaving(true);
    void dataApi
      .exportHistory(start, null)
      .then((path) => toast(t("export.saved", { path })), fail)
      .finally(() => setSaving(false));
  };
  return (
    <>
      <PageTitle
        meta={data && `${time(data.listenedSec)} · ${t("statsPage.listens", { count: data.plays, n: data.plays.toLocaleString(i18n.language) })}`}
        actions={
          <div className="flex flex-wrap gap-2.5">
            <Link to="/history" className={secondaryButton}>
              <ClockIcon className="size-[18px]" />
              {t("history.title")}
            </Link>
            <Link to="/blend" className={secondaryButton}>
              <UsersIcon className="size-[18px]" />
              {t("statsPage.blend")}
            </Link>
            <Link to="/stats/year" className={primaryButton}>
              <SparkleIcon className="size-[18px]" />
              {t("stats.year")}
            </Link>
          </div>
        }
      >
        {t("stats.title")}
      </PageTitle>
      <div className="flex flex-wrap items-center justify-between gap-3">
        <Segmented label={t("statsPage.range")} value={range} options={RANGES.map((r) => [r, t(r === "year" ? "statsPage.thisYear" : `stats.${r}`)] as const)} onChange={setRange} />
        <button type="button" className={smallButton} disabled={!data?.plays || saving} onClick={save}>
          <ShareIcon className="size-4" />
          {t("statsPage.csv")}
        </button>
      </div>
      {error ? (
        <ErrorState error={toApiError(error)} retry={() => void refetch()} />
      ) : !data ? (
        <Skeleton />
      ) : data.plays === 0 ? (
        <Empty text={t("stats.empty")} />
      ) : (
        <Report stats={data} range={range} />
      )}
    </>
  );
}
