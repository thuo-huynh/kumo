/** The pieces of the statistics pages. */
import { useTranslation } from "react-i18next";
import { Link } from "react-router";
import type { Stats } from "../lib/data";
import { usePlayer } from "../player/store";
import { Cover } from "./Cover";

export function useListeningTime() {
  const { t } = useTranslation();
  return (seconds: number) => {
    const minutes = Math.round(seconds / 60);
    const h = Math.floor(minutes / 60);
    return h ? t("stats.hours", { h, m: minutes % 60 }) : t("stats.minutes", { m: minutes });
  };
}

export function Totals({ stats }: { stats: Stats }) {
  const { t } = useTranslation();
  const time = useListeningTime();
  const tiles = [
    [t("stats.plays"), String(stats.plays)],
    [t("stats.time"), time(stats.listenedSec)],
  ];
  return (
    <dl className="my-5 flex flex-wrap gap-3">
      {tiles.map(([label, value]) => (
        <div key={label} className="min-w-48 rounded-surface border border-hairline-subtle bg-bg-raised px-5 py-4">
          <dt className="text-[12px] text-fg-secondary">{label}</dt>
          <dd className="font-display text-[28px] font-extrabold">{value}</dd>
        </div>
      ))}
    </dl>
  );
}

const row = "flex h-14 w-full items-center gap-3 rounded-control px-2 text-left";

function Line({ rank, cover, title, sub, plays }: { rank: number; cover?: React.ReactNode; title: string; sub?: string; plays: number }) {
  const { t } = useTranslation();
  return (
    <>
      <span className="w-6 shrink-0 text-center font-mono text-[12px] text-fg-secondary">{rank}</span>
      {cover}
      <span className="min-w-0 flex-1">
        <span className="block truncate font-semibold">{title}</span>
        {sub && <span className="block truncate text-[13px] text-fg-secondary">{sub}</span>}
      </span>
      <span className="shrink-0 font-mono text-[12px] text-fg-secondary">{t("stats.times", { count: plays })}</span>
    </>
  );
}

export function Tops({ stats }: { stats: Stats }) {
  const { t } = useTranslation();
  const tracks = stats.tracks.map((x) => x.track);
  const list = (title: string, items: React.ReactNode[]) =>
    items.length > 0 && (
      <section className="min-w-0 flex-1 basis-80">
        <h2 className="mb-2 font-display text-[18px] font-bold">{title}</h2>
        <ol>{items}</ol>
      </section>
    );
  return (
    <div className="flex flex-wrap gap-8">
      {list(
        t("stats.tracks"),
        stats.tracks.map(({ track, plays }, i) => (
          <li key={track.videoId}>
            <button type="button" className={`${row} hover:bg-overlay-hover`} onClick={() => usePlayer.getState().playQueue(tracks, i)}>
              <Line
                rank={i + 1}
                cover={<Cover url={track.thumbnailUrl} size={40} alt="" />}
                title={track.title}
                sub={track.artists.join(", ")}
                plays={plays}
              />
            </button>
          </li>
        )),
      )}
      {list(
        t("stats.artists"),
        stats.artists.map((artist, i) => {
          const line = <Line rank={i + 1} title={artist.name} plays={artist.plays} />;
          return (
            <li key={artist.name}>
              {artist.id ? (
                <Link to={`/artist/${artist.id}`} className={`${row} hover:bg-overlay-hover`}>
                  {line}
                </Link>
              ) : (
                <div className={row}>{line}</div>
              )}
            </li>
          );
        }),
      )}
      {list(
        t("stats.albums"),
        stats.albums.map((album, i) => {
          const line = (
            <Line
              rank={i + 1}
              cover={<Cover url={album.thumbnailUrl} size={40} alt="" />}
              title={album.title}
              plays={album.plays}
            />
          );
          return (
            <li key={album.browseId ?? `${album.title}-${i}`}>
              {album.browseId ? (
                <Link to={`/album/${album.browseId}`} className={`${row} hover:bg-overlay-hover`}>
                  {line}
                </Link>
              ) : (
                <div className={row}>{line}</div>
              )}
            </li>
          );
        }),
      )}
    </div>
  );
}

/** One hue, darker for more; the numbers are in the cells for screen readers. */
export function Heatmap({ values }: { values: number[][] }) {
  const { t, i18n } = useTranslation();
  const max = Math.max(1, ...values.flat());
  // 2024-01-01 was a Monday.
  const weekday = new Intl.DateTimeFormat(i18n.language, { weekday: "short" });
  const days = values.map((_, i) => weekday.format(new Date(2024, 0, 1 + i)));
  const hour = (h: number) => `${String(h).padStart(2, "0")}:00`;
  const shade = (value: number) => ({ opacity: 0.2 + 0.8 * (value / max) });
  return (
    <section className="my-8 max-w-4xl">
      <h2 className="mb-2 font-display text-[18px] font-bold">{t("stats.heatmap")}</h2>
      <table aria-label={t("stats.heatmap")} className="w-full table-fixed border-separate border-spacing-0.5">
        <thead>
          <tr>
            <td className="w-10" />
            {Array.from({ length: 24 }, (_, h) => (
              <th key={h} scope="col" className="text-left font-mono text-[10px] font-normal text-fg-secondary">
                <span className={h % 6 ? "sr-only" : ""}>{h}</span>
              </th>
            ))}
          </tr>
        </thead>
        <tbody>
          {values.map((hours, day) => (
            <tr key={days[day]}>
              <th scope="row" className="text-left text-[11px] font-normal text-fg-secondary">
                {days[day]}
              </th>
              {hours.map((value, h) => (
                <td key={h} title={`${days[day]} ${hour(h)} · ${t("stats.times", { count: value })}`}>
                  <span className="block h-4 overflow-hidden rounded-[3px] bg-overlay-hover">
                    {value > 0 && <span className="block h-full bg-accent" style={shade(value)} />}
                  </span>
                  <span className="sr-only">{value}</span>
                </td>
              ))}
            </tr>
          ))}
        </tbody>
      </table>
      <div className="mt-2 flex items-center justify-end gap-1 text-[11px] text-fg-secondary" aria-hidden>
        {t("stats.less")}
        {[0.25, 0.5, 0.75, 1].map((part) => (
          <span key={part} className="size-3 rounded-[3px] bg-accent" style={shade(part * max)} />
        ))}
        {t("stats.more")}
      </div>
    </section>
  );
}
