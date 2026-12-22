import { useState } from "react";
import { useTranslation } from "react-i18next";
import { Link } from "react-router";
import { Empty, ErrorState, Skeleton } from "../components/PageState";
import { Tops, Totals, useListeningTime } from "../components/Stats";
import { PageTitle, primaryButton, secondaryButton } from "../components/ui";
import { toApiError } from "../lib/api";
import { dataApi, type Stats } from "../lib/data";
import { useStats } from "../lib/useHistory";
import { yearCard } from "../lib/yearCard";
import { toast } from "../stores/ui";

function Year({ year }: { year: number }) {
  const { t } = useTranslation();
  const time = useListeningTime();
  const { data, error, refetch } = useStats(new Date(year, 0, 1).getTime(), new Date(year + 1, 0, 1).getTime());
  const save = async (stats: Stats) => {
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
  if (error) return <ErrorState error={toApiError(error)} retry={() => void refetch()} />;
  if (!data) return <Skeleton />;
  if (data.plays === 0) return <Empty text={t("stats.empty")} />;
  return (
    <>
      <Totals stats={data} />
      <button type="button" className={`mb-6 ${primaryButton}`} onClick={() => void save(data)}>
        {t("stats.save")}
      </button>
      <Tops stats={data} />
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
  return (
    <>
      <PageTitle>{t("stats.year")}</PageTitle>
      <div className="mt-4 flex items-center gap-3">
        <label className="flex items-center gap-2 text-[13px]">
          {t("stats.yearLabel")}
          <select
            value={year}
            onChange={(e) => setChosen(Number(e.target.value))}
            className="h-9 rounded-control border border-hairline-control bg-bg-base px-3"
          >
            {(years.length ? years : [year]).map((y) => (
              <option key={y} value={y}>
                {y}
              </option>
            ))}
          </select>
        </label>
        <Link to="/stats" className={secondaryButton}>
          {t("stats.back")}
        </Link>
      </div>
      <Year year={year} />
    </>
  );
}
