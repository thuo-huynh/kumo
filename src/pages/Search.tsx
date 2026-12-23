import { useQuery, useQueryClient } from "@tanstack/react-query";
import { Tabs } from "radix-ui";
import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { Link, useSearchParams } from "react-router";
import CloseIcon from "../assets/icons/close.svg?react";
import SearchIcon from "../assets/icons/search.svg?react";
import { api, toApiError, type CatalogItem, type SearchFilter, type SearchResults } from "../lib/api";
import { Recognize } from "../components/Recognize";
import { dataApi } from "../lib/data";
import { localApi } from "../lib/local";
import { radioApi, type Category } from "../lib/radio";
import { useFail } from "../lib/useFail";
import { useCoverWash } from "../lib/useCoverColor";
import { describe, Grid, Shelf } from "../components/Card";
import { Cover } from "../components/Cover";
import { Empty, ErrorState, Skeleton } from "../components/PageState";
import { PlayCircle, TrackList } from "../components/TrackList";
import { caps, chip, ghostButton, moreLink, PageTitle, SectionTitle } from "../components/ui";
import { usePlayer } from "../player/store";

const DEBOUNCE_MS = 300;
/** Kept as a recent search once it has stood this long, so half-typed words are not. */
const SETTLED_MS = 1500;
const FILTERS: SearchFilter[] = ["songs", "albums", "artists", "playlists"];
const RECENT = ["searches"];

function items(results: SearchResults, filter: Exclude<SearchFilter, "songs">): CatalogItem[] {
  if (filter === "albums") return results.albums.map((a) => ({ type: "album", ...a }));
  if (filter === "artists") return results.artists.map((a) => ({ type: "artist", ...a }));
  return results.playlists.map((p) => ({ type: "playlist", ...p }));
}

/** The best match, large, in the colour of its cover. */
function Top({ item }: { item: CatalogItem }) {
  const { t } = useTranslation();
  const { title, sub, to } = describe(item, t);
  const wash = useCoverWash(item.thumbnailUrl);
  const box = "flex min-h-[268px] flex-col justify-end gap-4 rounded-surface border border-hairline-control p-6 text-left";
  const style = wash ? { backgroundImage: `linear-gradient(150deg, ${wash}, transparent)` } : undefined;
  const body = (
    <>
      <Cover url={item.thumbnailUrl ?? undefined} size={132} alt="" kind={item.type === "track" ? "album" : item.type} />
      <span className="min-w-0">
        <span className="line-clamp-2 font-display text-[28px] leading-[1.1] font-extrabold tracking-[-0.035em]">{title}</span>
        <span className={`mt-2 block ${caps}`}>{[item.type === "track" && t("kind.track"), sub].filter(Boolean).join(" · ")}</span>
      </span>
    </>
  );
  if (item.type !== "track")
    return (
      <Link to={to} className={`${box} hover:bg-overlay-hover`} style={style}>
        {body}
      </Link>
    );
  return (
    <div className={`relative ${box}`} style={style}>
      {body}
      <span className="absolute right-6 bottom-6">
        <PlayCircle size={54} label={t("track.play", { title })} onClick={() => usePlayer.getState().playQueue([item])} />
      </span>
    </div>
  );
}

function Results({ results, tab, see }: { results: SearchResults; tab: SearchFilter | "all"; see: (tab: SearchFilter) => void }) {
  const { t } = useTranslation();
  const all = tab === "all";
  const shown = all ? FILTERS : [tab];
  const empty = shown.every((f) => results[f].length === 0) && (!all || !results.top);
  if (empty) return <Empty text={t("search.empty")} />;
  const more = (filter: SearchFilter) =>
    all && (
      <button type="button" aria-label={t("searchPage.allOf", { name: t(`tab.${filter}`) })} className={moreLink} onClick={() => see(filter)}>
        {t("statsPage.seeAll")}
      </button>
    );
  const songs = results.songs.length > 0 && shown.includes("songs") && (
    <section className="min-w-0" aria-label={t("tab.songs")}>
      <SectionTitle more={more("songs")}>{t("tab.songs")}</SectionTitle>
      <TrackList tracks={all ? results.songs.slice(0, 4) : results.songs} />
    </section>
  );
  return (
    <>
      {all && results.top ? (
        <div className="grid gap-x-9 gap-y-9 min-[1200px]:grid-cols-[minmax(300px,380px)_minmax(0,1fr)]">
          <section aria-label={t("search.top")}>
            <SectionTitle>{t("search.top")}</SectionTitle>
            <Top item={results.top} />
          </section>
          {songs}
        </div>
      ) : (
        songs
      )}
      {shown.map((filter) => {
        if (filter === "songs" || !results[filter].length) return null;
        const found = items(results, filter);
        return all ? (
          <Shelf key={filter} title={t(`tab.${filter}`)} items={found} more={more(filter)} />
        ) : (
          <section key={filter} aria-label={t(`tab.${filter}`)}>
            <Grid items={found} />
          </section>
        );
      })}
    </>
  );
}

/** What the user already has comes first, and is found without a network. */
function Own({ query }: { query: string }) {
  const { t } = useTranslation();
  const own = useQuery({ queryKey: ["library", "search", query], queryFn: () => localApi.search(query) });
  if (!own.data?.length) return null;
  return (
    <section aria-label={t("local.own")}>
      <SectionTitle>{t("local.own")}</SectionTitle>
      <TrackList tracks={own.data.slice(0, 10)} />
    </section>
  );
}

function Recent({ search }: { search: (query: string) => void }) {
  const { t } = useTranslation();
  const client = useQueryClient();
  const fail = useFail();
  const recent = useQuery({ queryKey: RECENT, queryFn: dataApi.searches }).data ?? [];
  if (!recent.length) return null;
  const forget = (query?: string) => dataApi.forgetSearch(query).then(() => client.invalidateQueries({ queryKey: RECENT }), fail);
  return (
    <section aria-label={t("searchPage.recent")}>
      <div className="mb-3 flex items-center justify-between">
        <h2 className={caps}>{t("searchPage.recent")}</h2>
        <button type="button" className={`${ghostButton} !h-9 !text-[13px]`} onClick={() => void forget()}>
          {t("searchPage.forgetAll")}
        </button>
      </div>
      <ul className="flex flex-wrap gap-2">
        {recent.map((query) => (
          <li key={query} className="flex max-w-full items-center rounded-full border border-hairline-control hover:bg-overlay-hover">
            <button type="button" className="h-9 min-w-0 truncate rounded-full pr-1 pl-4 text-[13px] font-semibold" onClick={() => search(query)}>
              {query}
            </button>
            <button
              type="button"
              aria-label={t("searchPage.forget", { query })}
              className="flex size-9 shrink-0 items-center justify-center rounded-full text-fg-secondary hover:text-fg-primary"
              onClick={() => void forget(query)}
            >
              <CloseIcon className="size-3.5" />
            </button>
          </li>
        ))}
      </ul>
    </section>
  );
}

/** Far enough apart to tell neighbours from each other. */
const hue = (index: number) => (index * 47 + 12) % 360;

function Tile({ category, index }: { category: Category; index: number }) {
  const colour = `hsl(${hue(index)} 60% 45%)`;
  return (
    <Link
      to={`/search?genre=${encodeURIComponent(category.params)}`}
      className="flex h-[92px] flex-col justify-between rounded-surface border p-4 hover:brightness-110"
      style={{
        borderColor: `color-mix(in srgb, ${colour} 45%, transparent)`,
        backgroundImage: `linear-gradient(135deg, color-mix(in srgb, ${colour} 22%, transparent), transparent)`,
      }}
    >
      <span aria-hidden className="font-mono text-[11px] text-fg-secondary">
        {String(index + 1).padStart(2, "0")}
      </span>
      <span className="truncate font-display text-[16px] font-bold">{category.title}</span>
    </Link>
  );
}

/** Before anything is typed: recent searches, and the Catalog's own moods and genres. */
function Browse({ search }: { search: (query: string) => void }) {
  const { t } = useTranslation();
  const { data } = useQuery({ queryKey: ["radioCategories"], queryFn: radioApi.categories, staleTime: Infinity });
  const groups = [...new Set((data ?? []).map((c) => c.group))];
  const of = (group: string) => data!.filter((c) => c.group === group);
  return (
    <>
      <Recent search={search} />
      {!groups.length && <p className="text-fg-secondary">{t("search.hint")}</p>}
      {groups.map((group, i) => (
        <section key={group} aria-label={group}>
          <SectionTitle>{group}</SectionTitle>
          {/* The last group is the genres; the ones before are moods, which are few. */}
          {i < groups.length - 1 ? (
            <div className="flex flex-wrap gap-2">
              {of(group).map((c) => (
                <Link key={c.params} to={`/search?genre=${encodeURIComponent(c.params)}`} className={chip}>
                  {c.title}
                </Link>
              ))}
            </div>
          ) : (
            <div className="grid grid-cols-[repeat(auto-fill,minmax(190px,1fr))] gap-2.5">
              {of(group).map((c, index) => (
                <Tile key={c.params} category={c} index={index} />
              ))}
            </div>
          )}
        </section>
      ))}
    </>
  );
}

/** One mood or genre, as the Catalog fills it. */
function Genre({ params }: { params: string }) {
  const { t } = useTranslation();
  const categories = useQuery({ queryKey: ["radioCategories"], queryFn: radioApi.categories, staleTime: Infinity });
  const { data, error, refetch } = useQuery({ queryKey: ["catalog", "genre", params], queryFn: () => api.category(params), staleTime: 5 * 60 * 1000, retry: 1 });
  return (
    <>
      <PageTitle meta={<Link to="/search">{t("searchPage.browse")}</Link>}>{categories.data?.find((c) => c.params === params)?.title ?? t("searchPage.browse")}</PageTitle>
      {error ? (
        <ErrorState error={toApiError(error)} retry={() => void refetch()} />
      ) : !data ? (
        <Skeleton cards />
      ) : data.length ? (
        data.map((shelf, i) => <Shelf key={i} title={shelf.title} items={shelf.items} />)
      ) : (
        <Empty text={t("search.empty")} />
      )}
    </>
  );
}

function Find() {
  const { t } = useTranslation();
  const client = useQueryClient();
  const [params, setParams] = useSearchParams();
  const query = params.get("q") ?? "";
  const tab = (params.get("tab") ?? "all") as SearchFilter | "all";
  const [text, setText] = useState(query);
  const typed = query.trim();

  // Back/Forward changes the URL, and the box follows it.
  useEffect(() => setText(query), [query]);

  useEffect(() => {
    if (text === query) return;
    const timer = setTimeout(
      () => setParams((p) => ({ ...Object.fromEntries(p), q: text }), { replace: query !== "" }),
      DEBOUNCE_MS,
    );
    return () => clearTimeout(timer);
  }, [text, query, setParams]);

  const search = useQuery({
    queryKey: ["search", query, tab],
    queryFn: () => api.search(query, tab === "all" ? undefined : tab),
    enabled: typed !== "",
    staleTime: 5 * 60 * 1000,
    retry: 1,
  });

  // Rust keeps none in a Private session.
  useEffect(() => {
    if (!typed) return;
    const timer = setTimeout(
      () => void dataApi.addSearch(typed).then(() => client.invalidateQueries({ queryKey: RECENT }), () => {}),
      SETTLED_MS,
    );
    return () => clearTimeout(timer);
  }, [typed, client]);

  const see = (value: string) => setParams({ q: text, tab: value }, { replace: true });
  return (
    <>
      {!typed && <PageTitle>{t("search.title")}</PageTitle>}
      <div className="flex items-center gap-3">
        <span className="relative flex min-w-0 flex-1 items-center">
          <SearchIcon aria-hidden className="pointer-events-none absolute left-6 size-5 text-fg-secondary" />
          <input
            type="search"
            aria-label={t("search.title")}
            placeholder={t("search.placeholder")}
            value={text}
            autoFocus
            onChange={(e) => setText(e.target.value)}
            className="h-14 w-full rounded-full border border-hairline-control bg-transparent pr-6 pl-[58px] text-[16px] font-semibold placeholder:text-fg-secondary focus-visible:border-accent"
          />
        </span>
        <Recognize onFind={(song) => setParams({ q: song })} />
      </div>
      {!typed ? (
        <Browse search={(q) => setParams({ q })} />
      ) : (
        <Tabs.Root value={tab} onValueChange={see}>
          <Tabs.List aria-label={t("searchPage.kinds")} className="flex flex-wrap gap-2">
            {(["all", ...FILTERS] as const).map((value) => (
              <Tabs.Trigger
                key={value}
                value={value}
                className={`${chip} data-[state=active]:border-fg-primary data-[state=active]:bg-fg-primary data-[state=active]:text-fg-inverse`}
              >
                {t(value === "all" ? "search.all" : `tab.${value}`)}
              </Tabs.Trigger>
            ))}
          </Tabs.List>
          <Tabs.Content value={tab} className="mt-9 flex flex-col gap-9">
            {(tab === "all" || tab === "songs") && <Own query={query} />}
            {search.isError ? (
              <ErrorState error={toApiError(search.error)} retry={() => void search.refetch()} />
            ) : search.data ? (
              <Results results={search.data} tab={tab} see={see} />
            ) : (
              <Skeleton />
            )}
          </Tabs.Content>
        </Tabs.Root>
      )}
    </>
  );
}

export default function Search() {
  const genre = useSearchParams()[0].get("genre");
  return genre ? <Genre key={genre} params={genre} /> : <Find />;
}
