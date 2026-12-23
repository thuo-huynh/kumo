/** The Radio builder: up to five seeds and how far to stray from what is known. */
import { useMutation, useQuery } from "@tanstack/react-query";
import { useEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import CheckIcon from "../assets/icons/check.svg?react";
import CloseIcon from "../assets/icons/close.svg?react";
import PlayIcon from "../assets/icons/play.svg?react";
import PlusIcon from "../assets/icons/plus.svg?react";
import RadioIcon from "../assets/icons/radio.svg?react";
import { Cover } from "../components/Cover";
import { Empty, ErrorState, Skeleton } from "../components/PageState";
import { PlayButtons, TrackList } from "../components/TrackList";
import { chip, IconButton, mono, PageTitle, primaryButton, SearchField, secondaryButton, SectionTitle, select, Slider, smallButton } from "../components/ui";
import { api, toApiError } from "../lib/api";
import { dataApi } from "../lib/data";
import { useLibraryMutation } from "../lib/queries";
import { MAX_SEEDS, radioApi } from "../lib/radio";
import { removeRadio, saveRadio, useRadios, type PickedSeed, type SavedRadio } from "../lib/radios";
import { toast } from "../stores/ui";

const DEBOUNCE_MS = 300;
const tile = "relative flex aspect-square min-w-0 flex-col justify-end overflow-hidden rounded-surface";

function SeedTile({ picked, remove }: { picked: PickedSeed; remove: () => void }) {
  const { t } = useTranslation();
  return (
    <li>
      <div className={`${tile} border border-hairline-control bg-accent-tint`}>
        {picked.cover ? (
          <Cover url={picked.cover} size={200} alt="" fluid className="absolute inset-0" />
        ) : (
          <RadioIcon aria-hidden className="absolute top-4 left-4 size-6 text-accent" />
        )}
        <IconButton label={t("radio.remove", { name: picked.name })} className="absolute top-1.5 right-1.5 !size-9 bg-bg-base/85 !text-fg-primary" onClick={remove}>
          <CloseIcon className="size-4" />
        </IconButton>
      </div>
      <p className="mt-2.5 truncate font-semibold">{picked.name}</p>
    </li>
  );
}

export default function Radio() {
  const { t, i18n } = useTranslation();
  const [seeds, setSeeds] = useState<PickedSeed[]>([]);
  const [percent, setPercent] = useState(30);
  const [typed, setTyped] = useState("");
  const [query, setQuery] = useState("");
  const saved = useRadios();
  const box = useRef<HTMLInputElement>(null);
  const full = seeds.length >= MAX_SEEDS;
  const add = (picked: PickedSeed) => setSeeds((now) => (now.length >= MAX_SEEDS || now.some((s) => s.id === picked.id) ? now : [...now, picked]));

  useEffect(() => {
    const timer = setTimeout(() => setQuery(typed.trim()), DEBOUNCE_MS);
    return () => clearTimeout(timer);
  }, [typed]);
  const found = useQuery({ queryKey: ["catalog", "radioSearch", query], queryFn: () => api.search(query), enabled: !!query });
  const categories = useQuery({ queryKey: ["radioCategories"], queryFn: radioApi.categories, staleTime: Infinity }).data ?? [];
  const groups = [...new Set(categories.map((c) => c.group))];
  const pickCategory = (params: string) => {
    const c = categories.find((x) => x.params === params);
    if (c) add({ id: c.params, name: c.title, seed: { kind: "category", params: c.params } });
  };

  const made = useMutation({
    mutationFn: (radio: { name: string; seeds: PickedSeed[]; percent: number }) => radioApi.build(radio.seeds.map((s) => s.seed), radio.percent),
  });
  const name = seeds.map((s) => s.name).join(", ");
  const make = () => made.mutate({ name, seeds, percent });
  const open = (radio: SavedRadio) => {
    setSeeds(radio.seeds);
    setPercent(radio.percent);
    made.mutate(radio);
  };
  const keep = useLibraryMutation(
    (title: string) => dataApi.saveSmartList(title, made.data!),
    (_, title) => toast(t("smartLists.saved", { name: title })),
  );

  const results: PickedSeed[] = query
    ? [
        ...(found.data?.artists ?? []).slice(0, 4).map((a) => ({
          id: a.channelId,
          name: a.name,
          seed: { kind: "artist" as const, channelId: a.channelId },
          cover: a.thumbnailUrl ?? undefined,
        })),
        ...(found.data?.songs ?? []).slice(0, 6).map((s) => ({
          id: s.videoId,
          name: `${s.title} · ${s.artists.join(", ")}`,
          seed: { kind: "track" as const, videoId: s.videoId },
          cover: s.thumbnailUrl,
        })),
      ]
    : [];

  return (
    <>
      <PageTitle meta={t("radio.builderHint", { max: MAX_SEEDS })}>{t("radio.title")}</PageTitle>

      <ul aria-label={t("radio.seeds")} className="grid grid-cols-[repeat(5,minmax(0,170px))] gap-5">
        {seeds.map((s) => (
          <SeedTile key={s.id} picked={s} remove={() => setSeeds(seeds.filter((other) => other.id !== s.id))} />
        ))}
        {!full && (
          <li>
            <button
              type="button"
              className={`${tile} w-full items-center !justify-center gap-2 border border-dashed border-hairline-control font-semibold text-fg-secondary hover:bg-overlay-hover hover:text-fg-primary`}
              onClick={() => box.current?.focus()}
            >
              <PlusIcon className="size-6" />
              {t("radioPage.add")}
            </button>
          </li>
        )}
      </ul>

      <section className="flex flex-col gap-4" aria-label={t("radio.search")}>
        {full ? (
          <p className="text-fg-secondary">{t("radio.full", { max: MAX_SEEDS })}</p>
        ) : (
          <div className="flex flex-wrap gap-3">
            <SearchField ref={box} className="w-full max-w-md" aria-label={t("radio.search")} placeholder={t("radio.search")} value={typed} onChange={(e) => setTyped(e.target.value)} />
            {groups.length > 0 && (
              <select aria-label={t("radio.category")} className={select} value="" onChange={(e) => pickCategory(e.target.value)}>
                <option value="">{t("radio.category")}</option>
                {groups.map((group) => (
                  <optgroup key={group} label={group}>
                    {categories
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
          </div>
        )}
        {found.error && <ErrorState error={toApiError(found.error)} retry={() => void found.refetch()} />}
        {query && found.data && results.length === 0 && <Empty text={t("search.empty")} />}
        {results.length > 0 && (
          <div className="flex flex-wrap gap-2">
            {results.map((r) => (
              <button
                key={r.id}
                type="button"
                aria-label={t("radio.add", { name: r.name })}
                className={`${chip} max-w-full !pl-1.5`}
                disabled={full || seeds.some((s) => s.id === r.id)}
                onClick={() => add(r)}
              >
                <Cover url={r.cover} size={26} alt="" kind={r.seed.kind === "artist" ? "artist" : "album"} />
                <span className="truncate">{r.name}</span>
              </button>
            ))}
          </div>
        )}
        {!query && !full && groups.length > 0 && (
          <div role="group" aria-label={groups[0]} className="flex flex-wrap gap-2">
            {categories
              .filter((c) => c.group === groups[0])
              .map((c) => (
                <button
                  key={c.params}
                  type="button"
                  aria-label={t("radio.add", { name: c.title })}
                  className={chip}
                  disabled={seeds.some((s) => s.id === c.params)}
                  onClick={() => pickCategory(c.params)}
                >
                  {c.title}
                </button>
              ))}
          </div>
        )}
      </section>

      <div className="flex flex-wrap items-center gap-x-8 gap-y-4 border-y border-hairline-subtle py-5">
        <div className="flex min-w-[320px] flex-1 items-center gap-4 text-[14px] font-semibold">
          {t("radio.familiar")}
          <Slider label={t("radio.discovery")} text={t("radio.percentNew", { percent })} step={10} value={percent} onChange={setPercent} className="flex-1" />
          {t("radio.discover")}
          <span className={`w-28 text-right ${mono}`}>{t("radio.percentNew", { percent })}</span>
        </div>
        <button
          type="button"
          className={secondaryButton}
          disabled={!seeds.length}
          onClick={() => {
            saveRadio(seeds, percent);
            toast(t("radioPage.saved", { name }));
          }}
        >
          <CheckIcon className="size-[18px]" />
          {t("radioPage.save")}
        </button>
        <button type="button" className={primaryButton} disabled={!seeds.length || made.isPending} onClick={make}>
          <PlayIcon className="size-4" />
          {t("radio.make")}
        </button>
      </div>

      {made.isPending && <Skeleton />}
      {made.error && <ErrorState error={toApiError(made.error)} retry={() => made.mutate(made.variables!)} />}
      {made.data && made.data.length === 0 && <Empty text={t("radio.nothing")} />}
      {made.data && made.data.length > 0 && (
        <section aria-label={t("radioPage.made")} className="flex flex-col gap-5">
          <div className="flex flex-wrap items-center gap-3">
            <PlayButtons tracks={made.data} />
            <button
              type="button"
              className={secondaryButton}
              disabled={keep.isPending}
              onClick={() => keep.mutate(`Radio ${made.variables!.name} · ${new Date().toLocaleDateString(i18n.language)}`.slice(0, 100))}
            >
              {t("smartLists.save")}
            </button>
          </div>
          <TrackList tracks={made.data} />
        </section>
      )}

      {saved.length > 0 && (
        <section aria-label={t("radioPage.yours")}>
          <SectionTitle>{t("radioPage.yours")}</SectionTitle>
          <ul className="grid grid-cols-[repeat(auto-fit,minmax(min(100%,380px),1fr))] gap-x-11">
            {saved.map((radio) => (
              <li key={radio.id} className="flex items-center gap-4 border-b border-hairline-subtle py-3">
                <Cover url={radio.seeds.find((s) => s.cover)?.cover} size={52} alt="" />
                <div className="min-w-0 flex-1">
                  <div className="truncate font-semibold">{radio.name}</div>
                  <div className="text-[13px] text-fg-secondary">{t("radio.percentNew", { percent: radio.percent })}</div>
                </div>
                <button type="button" className={smallButton} aria-label={t("radioPage.openOne", { name: radio.name })} onClick={() => open(radio)}>
                  {t("radioPage.open")}
                </button>
                <IconButton label={t("radioPage.remove", { name: radio.name })} onClick={() => removeRadio(radio.id)}>
                  <CloseIcon className="size-4" />
                </IconButton>
              </li>
            ))}
          </ul>
        </section>
      )}
    </>
  );
}
