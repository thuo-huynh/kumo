import { useState } from "react";
import { useTranslation } from "react-i18next";
import { Link } from "react-router";
import { Empty, ErrorState, Skeleton } from "../components/PageState";
import { Heatmap, Tops, Totals } from "../components/Stats";
import { PageTitle, secondaryButton } from "../components/ui";
import { toApiError } from "../lib/api";
import { useStats } from "../lib/useHistory";

const RANGES = [
  ["week", 7],
  ["month", 30],
  ["all", null],
] as const;

/** Local midnight that starts the last `days` calendar days, today included. */
function since(days: number) {
  const now = new Date();
  return new Date(now.getFullYear(), now.getMonth(), now.getDate() - (days - 1)).getTime();
}

export default function Statistics() {
  const { t } = useTranslation();
  const [days, setDays] = useState<number | null>(7);
  const { data, error, refetch } = useStats(days === null ? null : since(days), null);
  return (
    <>
      <PageTitle>{t("stats.title")}</PageTitle>
      <div className="mt-4 flex gap-1">
        {RANGES.map(([name, value]) => (
          <button
            key={name}
            type="button"
            aria-pressed={days === value}
            className="h-8 rounded-control px-3 text-[13px] text-fg-secondary aria-pressed:bg-overlay-selected aria-pressed:text-fg-primary"
            onClick={() => setDays(value)}
          >
            {t(`stats.${name}`)}
          </button>
        ))}
        <Link to="/stats/year" className={`ml-auto ${secondaryButton}`}>
          {t("stats.year")}
        </Link>
      </div>
      {error ? (
        <ErrorState error={toApiError(error)} retry={() => void refetch()} />
      ) : !data ? (
        <Skeleton />
      ) : data.plays === 0 ? (
        <Empty text={t("stats.empty")} />
      ) : (
        <>
          <Totals stats={data} />
          <Tops stats={data} />
          <Heatmap values={data.heatmap} />
        </>
      )}
    </>
  );
}
