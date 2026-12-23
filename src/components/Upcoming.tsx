/** Releases still to come from Followed artists. Asked for, as it sends their names out. */
import { useState } from "react";
import { useTranslation } from "react-i18next";
import { api, toApiError, type ArtistSummary, type Upcoming as Release } from "../lib/api";
import { toast } from "../stores/ui";
import { secondaryButton, SectionTitle } from "./ui";

/** Whole days from today to a `YYYY-MM-DD` date. */
export function daysUntil(date: string, now = new Date()): number {
  const [y, m, d] = date.split("-").map(Number);
  return Math.round((Date.UTC(y, m - 1, d) - Date.UTC(now.getFullYear(), now.getMonth(), now.getDate())) / 86_400_000);
}

const pause = () => new Promise((resolve) => setTimeout(resolve, 1100));

/** One artist failing does not lose the others' releases. */
export async function collect(names: string[], fetch: (name: string) => Promise<Release[]>, wait = pause) {
  const releases: Release[] = [];
  let failed: unknown;
  for (const [i, name] of names.entries()) {
    // MusicBrainz allows one request a second.
    if (i > 0) await wait();
    try {
      releases.push(...(await fetch(name)));
    } catch (error) {
      failed = error;
    }
  }
  return { releases: releases.sort((a, b) => a.date.localeCompare(b.date)), failed };
}

export function Releases({ releases }: { releases: Release[] }) {
  const { t } = useTranslation();
  return (
    <ul className="mt-5 grid grid-cols-[repeat(auto-fill,minmax(260px,1fr))] gap-3.5">
      {releases.map((release) => (
        <li key={`${release.artist}:${release.title}:${release.date}`} className="flex items-center gap-4 border border-hairline-control p-4">
          <span className="min-w-0 flex-1">
            <span className="block truncate text-[16px] font-semibold">{release.title}</span>
            <span className="block truncate text-[14px] text-fg-secondary">
              {release.artist} · {release.date}
            </span>
          </span>
          <span className="font-mono text-[13px] whitespace-nowrap text-accent">{t("upcoming.days", { count: daysUntil(release.date) })}</span>
        </li>
      ))}
    </ul>
  );
}

export function Upcoming({ artists }: { artists: ArtistSummary[] }) {
  const { t } = useTranslation();
  const [found, setFound] = useState<Release[] | null>(null);
  const [busy, setBusy] = useState(false);

  const check = async () => {
    setBusy(true);
    const { releases, failed } = await collect(
      artists.map((artist) => artist.name),
      api.upcoming,
    );
    // With nothing found, a failure must not read as "nothing announced".
    if (failed) toast(t(`error.${toApiError(failed).code}`), "error");
    if (releases.length || !failed) setFound(releases);
    setBusy(false);
  };

  return (
    <section>
      <SectionTitle>{t("upcoming.title")}</SectionTitle>
      <p className="mb-4 max-w-2xl text-fg-secondary">{t("upcoming.hint")}</p>
      <button type="button" className={secondaryButton} disabled={busy} onClick={() => void check()}>
        {t(busy ? "upcoming.checking" : "upcoming.check")}
      </button>
      {found?.length === 0 && <p className="mt-3 text-fg-secondary">{t("upcoming.none")}</p>}
      {!!found?.length && <Releases releases={found} />}
    </section>
  );
}
