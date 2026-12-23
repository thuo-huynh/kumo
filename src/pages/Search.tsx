import { useQuery } from "@tanstack/react-query";
import { Tabs } from "radix-ui";
import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { useSearchParams } from "react-router";
import { api, toApiError, type CatalogItem, type SearchFilter, type SearchResults } from "../lib/api";
import { Recognize } from "../components/Recognize";
import { localApi } from "../lib/local";
import { Card, Grid } from "../components/Card";
import { Empty, ErrorState, Skeleton } from "../components/PageState";
import { TrackList } from "../components/TrackList";
import { PageTitle } from "../components/ui";

const DEBOUNCE_MS = 300;
const FILTERS: SearchFilter[] = ["songs", "albums", "artists", "playlists"];

function items(results: SearchResults, filter: Exclude<SearchFilter, "songs">): CatalogItem[] {
  if (filter === "albums") return results.albums.map((a) => ({ type: "album", ...a }));
  if (filter === "artists") return results.artists.map((a) => ({ type: "artist", ...a }));
  return results.playlists.map((p) => ({ type: "playlist", ...p }));
}

function Results({ results, tab }: { results: SearchResults; tab: SearchFilter | "all" }) {
  const { t } = useTranslation();
  const shown = tab === "all" ? FILTERS : [tab];
  const empty = shown.every((f) => results[f].length === 0) && (tab !== "all" || !results.top);
  if (empty) return <Empty text={t("search.empty")} />;
  return (
    <>
      {tab === "all" && results.top && (
        <section className="mt-6">
          <h2 className="mb-3 font-display text-[22px] font-bold">{t("search.top")}</h2>
          <Card item={results.top} />
        </section>
      )}
      {shown.map(
        (filter) =>
          results[filter].length > 0 && (
            <section key={filter} className="mt-6">
              <h2 className="mb-2 font-display text-[22px] font-bold">{t(`tab.${filter}`)}</h2>
              {filter === "songs" ? <TrackList tracks={results.songs} /> : <Grid items={items(results, filter)} />}
            </section>
          ),
      )}
    </>
  );
}

/** What the user already has comes first, and is found without a network. */
function Own({ query }: { query: string }) {
  const { t } = useTranslation();
  const own = useQuery({ queryKey: ["library", "search", query], queryFn: () => localApi.search(query) });
  if (!own.data?.length) return null;
  return (
    <section className="mt-6" aria-label={t("local.own")}>
      <h2 className="mb-2 font-display text-[22px] font-bold">{t("local.own")}</h2>
      <TrackList tracks={own.data.slice(0, 10)} />
    </section>
  );
}

export default function Search() {
  const { t } = useTranslation();
  const [params, setParams] = useSearchParams();
  const query = params.get("q") ?? "";
  const tab = (params.get("tab") ?? "all") as SearchFilter | "all";
  const [text, setText] = useState(query);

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
    enabled: query.trim() !== "",
    staleTime: 5 * 60 * 1000,
    retry: 1,
  });

  return (
    <>
      <PageTitle>{t("search.title")}</PageTitle>
      <div className="mt-5 flex items-center gap-2">
        <input
          type="search"
          aria-label={t("search.title")}
          placeholder={t("search.placeholder")}
          value={text}
          autoFocus
          onChange={(e) => setText(e.target.value)}
          className="h-11 w-full max-w-xl rounded-control border border-hairline-control bg-bg-sunken px-4"
        />
        <Recognize onFind={(song) => setParams({ q: song })} />
      </div>
      <Tabs.Root value={tab} onValueChange={(value) => setParams({ q: text, tab: value }, { replace: true })}>
        <Tabs.List className="mt-4 flex gap-1">
          {(["all", ...FILTERS] as const).map((value) => (
            <Tabs.Trigger
              key={value}
              value={value}
              className="h-8 rounded-control px-3 text-[13px] text-fg-secondary data-[state=active]:bg-overlay-selected data-[state=active]:text-fg-primary"
            >
              {t(value === "all" ? "search.all" : `tab.${value}`)}
            </Tabs.Trigger>
          ))}
        </Tabs.List>
        <Tabs.Content value={tab}>
          {query.trim() !== "" && (tab === "all" || tab === "songs") && <Own query={query} />}
          {query.trim() === "" ? (
            <Empty text={t("search.hint")} />
          ) : search.isError ? (
            <ErrorState error={toApiError(search.error)} retry={() => void search.refetch()} />
          ) : search.data ? (
            <Results results={search.data} tab={tab} />
          ) : (
            <Skeleton />
          )}
        </Tabs.Content>
      </Tabs.Root>
    </>
  );
}
