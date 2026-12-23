/** The pieces of the statistics pages. */
import { useState, type ReactNode } from "react";
import { useTranslation } from "react-i18next";
import { Link } from "react-router";
import type { Stats } from "../lib/data";
import { usePlayer } from "../player/store";
import { Cover } from "./Cover";
import { caps, moreLink, SectionTitle } from "./ui";

export function useListeningTime() {
  const { t } = useTranslation();
  return (seconds: number) => {
    const minutes = Math.round(seconds / 60);
    const h = Math.floor(minutes / 60);
    return h ? t("stats.hours", { h, m: minutes % 60 }) : t("stats.minutes", { m: minutes });
  };
}

/** The year's or the page's largest numbers, side by side. */
export function Figures({ figures }: { figures: { label: string; value: string; about?: string }[] }) {
  return (
    <dl className="grid grid-cols-[repeat(auto-fit,minmax(190px,1fr))] gap-y-6">
      {figures.map(({ label, value, about }) => (
        <div key={label} className="flex flex-col border-l border-hairline-control pl-5">
          <dt className={caps}>{label}</dt>
          <dd className="mt-1 font-display text-[34px] leading-tight font-extrabold tracking-[-0.03em]">{value}</dd>
          {about && <dd className="mt-0.5 text-[14px] text-fg-secondary">{about}</dd>}
        </div>
      ))}
    </dl>
  );
}

export interface Column {
  /** What the axis says under it; empty where there is no room. */
  short: string;
  name: string;
  seconds: number;
}

/** Listening over time, one column for each day, month or year. The same numbers are in a table for screen readers. */
export function Listened({ columns }: { columns: Column[] }) {
  const { t } = useTranslation();
  const time = useListeningTime();
  const most = Math.max(1, ...columns.map((c) => c.seconds));
  const hours = most >= 3600 * 2;
  const unit = (seconds: number) => {
    const n = seconds / (hours ? 3600 : 60);
    return n >= 10 || n === 0 ? String(Math.round(n)) : n.toFixed(1).replace(/\.0$/, "");
  };
  const roomy = columns.length <= 14;
  return (
    <figure>
      <figcaption className={`mb-3 ${caps}`}>{t(hours ? "statsPage.hoursOf" : "statsPage.minutesOf")}</figcaption>
      <div aria-hidden className="flex h-[210px] items-end gap-1.5 border-b border-hairline-control">
        {columns.map((column, i) => (
          <div key={column.name} title={`${column.name} · ${time(column.seconds)}`} className="group/bar flex h-full min-w-0 flex-1 flex-col justify-end">
            {(roomy || column.seconds === most) && column.seconds > 0 && (
              <span className="mb-1.5 text-center font-mono text-[12px] whitespace-nowrap text-fg-secondary">{unit(column.seconds)}</span>
            )}
            <span
              className={`block rounded-t-surface ${i === columns.length - 1 ? "bg-accent" : "bg-overlay-selected group-hover/bar:bg-fg-secondary"}`}
              style={{ height: `${(column.seconds / most) * 82}%`, minHeight: column.seconds ? 3 : 0 }}
            />
          </div>
        ))}
      </div>
      <div aria-hidden className="mt-2 flex gap-1.5">
        {columns.map((column) => (
          <span key={column.name} className="min-w-0 flex-1 text-center font-mono text-[12px] whitespace-nowrap text-fg-secondary">
            {column.short}
          </span>
        ))}
      </div>
      <table className="sr-only">
        <caption>{t("stats.time")}</caption>
        <tbody>
          {columns.map((column) => (
            <tr key={column.name}>
              <th scope="row">{column.name}</th>
              <td>{time(column.seconds)}</td>
            </tr>
          ))}
        </tbody>
      </table>
    </figure>
  );
}

const SHOWN = 5;

interface Ranked {
  key: string;
  title: string;
  sub?: string;
  cover: ReactNode;
  plays: number;
  to?: string;
  play?: () => void;
}

function Ranking({ title, items }: { title: string; items: Ranked[] }) {
  const { t } = useTranslation();
  const [all, setAll] = useState(false);
  if (!items.length) return null;
  const most = items[0].plays;
  const row = "flex h-[60px] w-full items-center gap-3.5 rounded-surface px-2 text-left";
  return (
    <section aria-label={title} className="min-w-0">
      <SectionTitle
        more={
          items.length > SHOWN && (
            <button type="button" className={moreLink} aria-expanded={all} onClick={() => setAll(!all)}>
              {t(all ? "statsPage.fewer" : "statsPage.seeAll")}
            </button>
          )
        }
      >
        {title}
      </SectionTitle>
      <ol className="-mx-2">
        {items.slice(0, all ? undefined : SHOWN).map((item, i) => {
          const body = (
            <>
              <span className="w-6 shrink-0 font-mono text-[13px] text-fg-secondary">{String(i + 1).padStart(2, "0")}</span>
              {item.cover}
              <span className="min-w-0 flex-1">
                <span className="flex items-baseline gap-3">
                  <span className="min-w-0 flex-1 truncate font-semibold">
                    {item.title}
                    {item.sub && <span className="ml-2 text-[14px] font-normal text-fg-secondary">{item.sub}</span>}
                  </span>
                  <span className="shrink-0 font-mono text-[12px] text-fg-secondary">{t("stats.times", { count: item.plays })}</span>
                </span>
                <span aria-hidden className="mt-2 block h-0.5 bg-hairline-control">
                  <span className="block h-full bg-accent" style={{ width: `${(item.plays / most) * 100}%` }} />
                </span>
              </span>
            </>
          );
          return (
            <li key={item.key}>
              {item.play ? (
                <button type="button" aria-label={t("track.play", { title: item.title })} className={`${row} hover:bg-overlay-hover`} onClick={item.play}>
                  {body}
                </button>
              ) : item.to ? (
                <Link to={item.to} className={`${row} hover:bg-overlay-hover`}>
                  {body}
                </Link>
              ) : (
                <div className={row}>{body}</div>
              )}
            </li>
          );
        })}
      </ol>
    </section>
  );
}

export function Tops({ stats }: { stats: Stats }) {
  const { t } = useTranslation();
  const tracks = stats.tracks.map((x) => x.track);
  return (
    <div className="grid grid-cols-[repeat(auto-fit,minmax(min(100%,360px),1fr))] gap-x-11 gap-y-9">
      <Ranking
        title={t("stats.tracks")}
        items={stats.tracks.map(({ track, plays }, i) => ({
          key: track.videoId,
          title: track.title,
          sub: track.artists.join(", "),
          cover: <Cover url={track.thumbnailUrl} size={44} alt="" />,
          plays,
          play: () => usePlayer.getState().playQueue(tracks, i),
        }))}
      />
      <Ranking
        title={t("stats.artists")}
        items={stats.artists.map((artist) => ({
          key: artist.name,
          title: artist.name,
          cover: <Cover url={artist.thumbnailUrl} size={44} alt="" kind="artist" />,
          plays: artist.plays,
          to: artist.id && `/artist/${artist.id}`,
        }))}
      />
      <Ranking
        title={t("stats.albums")}
        items={stats.albums.map((album, i) => ({
          key: album.browseId ?? `${album.title}-${i}`,
          title: album.title,
          cover: <Cover url={album.thumbnailUrl} size={44} alt="" />,
          plays: album.plays,
          to: album.browseId && `/album/${album.browseId}`,
        }))}
      />
    </div>
  );
}

/** One hue, stronger for more; the numbers are in the cells for screen readers. */
export function Heatmap({ values }: { values: number[][] }) {
  const { t, i18n } = useTranslation();
  const max = Math.max(1, ...values.flat());
  // 2024-01-01 was a Monday.
  const weekday = new Intl.DateTimeFormat(i18n.language, { weekday: "short" });
  const days = values.map((_, i) => weekday.format(new Date(2024, 0, 1 + i)));
  const hour = (h: number) => `${String(h).padStart(2, "0")}:00`;
  const shade = (value: number) => ({ opacity: 0.2 + 0.8 * (value / max) });
  return (
    <section aria-label={t("stats.heatmap")}>
      <SectionTitle
        more={
          <span className="flex items-center gap-1 text-[13px] text-fg-secondary" aria-hidden>
            {t("stats.less")}
            {[0.25, 0.5, 0.75, 1].map((part) => (
              <span key={part} className="size-3 bg-accent" style={shade(part * max)} />
            ))}
            {t("stats.more")}
          </span>
        }
      >
        {t("stats.heatmap")}
      </SectionTitle>
      <table aria-label={t("stats.heatmap")} className="-ml-[3px] w-full table-fixed border-separate border-spacing-[3px]">
        <tbody>
          {values.map((hours, day) => (
            <tr key={days[day]}>
              <th scope="row" className="w-11 text-left font-mono text-[12px] font-normal text-fg-secondary">
                {days[day]}
              </th>
              {hours.map((value, h) => (
                <td key={h} className="p-0" title={`${days[day]} ${hour(h)} · ${t("stats.times", { count: value })}`}>
                  <span className="block h-[22px] bg-overlay-hover">
                    {value > 0 && <span className="block h-full bg-accent" style={shade(value)} />}
                  </span>
                  <span className="sr-only">{value}</span>
                </td>
              ))}
            </tr>
          ))}
        </tbody>
        <tfoot>
          <tr>
            <td className="w-11" />
            {Array.from({ length: 24 }, (_, h) => (
              <th key={h} scope="col" className="p-0 text-left font-mono text-[12px] font-normal text-fg-secondary">
                <span className={h % 3 ? "sr-only" : ""}>{String(h).padStart(2, "0")}</span>
              </th>
            ))}
          </tr>
        </tfoot>
      </table>
    </section>
  );
}
