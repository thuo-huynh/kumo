/** The Radio builder: up to five seeds and how far to stray from what is known. */
import { useMutation, useQuery } from "@tanstack/react-query";
import { useState } from "react";
import { useTranslation } from "react-i18next";
import CloseIcon from "../assets/icons/close.svg?react";
import { Empty, ErrorState, Skeleton } from "../components/PageState";
import { PlayButtons, TrackList } from "../components/TrackList";
import { PageTitle, primaryButton, secondaryButton } from "../components/ui";
import { api, toApiError } from "../lib/api";
import { MAX_SEEDS, radioApi, type Seed } from "../lib/radio";

interface Picked {
  id: string;
  name: string;
  seed: Seed;
}

const field = "h-9 rounded-control border border-hairline-control bg-bg-sunken px-3";

export default function Radio() {
  const { t } = useTranslation();
  const [seeds, setSeeds] = useState<Picked[]>([]);
  const [percent, setPercent] = useState(30);
  const [typed, setTyped] = useState("");
  const [query, setQuery] = useState("");
  const full = seeds.length >= MAX_SEEDS;
  const add = (picked: Picked) =>
    setSeeds((now) => (now.length >= MAX_SEEDS || now.some((s) => s.id === picked.id) ? now : [...now, picked]));

  const found = useQuery({
    queryKey: ["catalog", "radioSearch", query],
    queryFn: () => api.search(query),
    enabled: !!query,
  });
  const categories = useQuery({ queryKey: ["radioCategories"], queryFn: radioApi.categories, staleTime: Infinity });
  const groups = [...new Set((categories.data ?? []).map((c) => c.group))];
  const made = useMutation({ mutationFn: () => radioApi.build(seeds.map((s) => s.seed), percent) });

  const results: Picked[] = [
    ...(found.data?.artists ?? []).slice(0, 4).map((a) => ({
      id: a.channelId,
      name: a.name,
      seed: { kind: "artist" as const, channelId: a.channelId },
    })),
    ...(found.data?.songs ?? []).slice(0, 6).map((s) => ({
      id: s.videoId,
      name: `${s.title} · ${s.artists.join(", ")}`,
      seed: { kind: "track" as const, videoId: s.videoId },
    })),
  ];

  return (
    <>
      <PageTitle>{t("radio.title")}</PageTitle>
      <p className="mt-1 text-fg-secondary">{t("radio.builderHint", { max: MAX_SEEDS })}</p>

      <ul aria-label={t("radio.seeds")} className="mt-4 flex min-h-9 flex-wrap gap-2">
        {seeds.map((s) => (
          <li key={s.id}>
            <button
              type="button"
              aria-label={t("radio.remove", { name: s.name })}
              className={secondaryButton}
              onClick={() => setSeeds(seeds.filter((other) => other.id !== s.id))}
            >
              {s.name}
              <CloseIcon className="size-3" />
            </button>
          </li>
        ))}
      </ul>
      {full && <p className="text-[13px] text-fg-secondary">{t("radio.full", { max: MAX_SEEDS })}</p>}

      <form
        className="mt-3 flex max-w-xl flex-wrap gap-2"
        onSubmit={(e) => {
          e.preventDefault();
          setQuery(typed.trim());
        }}
      >
        <input
          type="search"
          aria-label={t("radio.search")}
          placeholder={t("radio.search")}
          value={typed}
          onChange={(e) => setTyped(e.target.value)}
          className={`min-w-0 flex-1 ${field}`}
        />
        <button type="submit" className={secondaryButton}>
          {t("nav.search")}
        </button>
        {groups.length > 0 && (
          <select
            aria-label={t("radio.category")}
            className={field}
            disabled={full}
            value=""
            onChange={(e) => {
              const c = categories.data!.find((x) => x.params === e.target.value);
              if (c) add({ id: c.params, name: c.title, seed: { kind: "category", params: c.params } });
            }}
          >
            <option value="">{t("radio.category")}</option>
            {groups.map((group) => (
              <optgroup key={group} label={group}>
                {categories.data!
                  .filter((c) => c.group === group)
                  .map((c) => (
                    <option key={c.params} value={c.params}>
                      {c.title}
                    </option>
                  ))}
              </optgroup>
            ))}
          </select>
        )}
      </form>
      {found.error && <ErrorState error={toApiError(found.error)} retry={() => void found.refetch()} />}
      {query && found.data && results.length === 0 && <Empty text={t("search.empty")} />}
      <div className="mt-2 flex flex-wrap gap-2">
        {results.map((r) => (
          <button
            key={r.id}
            type="button"
            aria-label={t("radio.add", { name: r.name })}
            className={secondaryButton}
            disabled={full || seeds.some((s) => s.id === r.id)}
            onClick={() => add(r)}
          >
            + {r.name}
          </button>
        ))}
      </div>

      <label className="mt-5 flex max-w-xl items-center gap-3">
        {t("radio.familiar")}
        <input
          type="range"
          min={0}
          max={100}
          step={10}
          aria-label={t("radio.discovery")}
          aria-valuetext={t("radio.percentNew", { percent })}
          className="flex-1 accent-(--k-accent-base)"
          value={percent}
          onChange={(e) => setPercent(Number(e.target.value))}
        />
        {t("radio.discover")}
      </label>
      <p className="text-[13px] text-fg-secondary">{t("radio.percentNew", { percent })}</p>

      <button
        type="button"
        className={`mt-4 ${primaryButton}`}
        disabled={!seeds.length || made.isPending}
        onClick={() => made.mutate()}
      >
        {t("radio.make")}
      </button>

      {made.isPending && <Skeleton />}
      {made.error && <ErrorState error={toApiError(made.error)} retry={() => made.mutate()} />}
      {made.data && made.data.length === 0 && <Empty text={t("radio.nothing")} />}
      {made.data && made.data.length > 0 && (
        <section className="mt-6">
          <PlayButtons tracks={made.data} />
          <div className="mt-3">
            <TrackList tracks={made.data} />
          </div>
        </section>
      )}
    </>
  );
}
