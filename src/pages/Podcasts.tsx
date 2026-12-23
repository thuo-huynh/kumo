import { useQuery } from "@tanstack/react-query";
import { useState } from "react";
import { useTranslation } from "react-i18next";
import { useSearchParams } from "react-router";
import { Empty, ErrorState, Skeleton } from "../components/PageState";
import { ShowGrid, useOpenShow } from "../components/ShowGrid";
import { PartList } from "../components/Spoken";
import { PageTitle, primaryButton } from "../components/ui";
import { toApiError } from "../lib/api";
import { showsApi, useShelf, type ShowKind } from "../lib/shows";

export const heading = "mt-8 mb-2 font-display text-[22px] font-bold";
export const field = "h-9 rounded-control border border-hairline-control bg-bg-base px-3 text-[13px]";

/** What is followed, and what to go on with. */
export function ShelfView({ kind }: { kind: ShowKind }) {
  const { t } = useTranslation();
  const { data, error, refetch } = useShelf(kind);
  if (error) return <ErrorState error={toApiError(error)} retry={() => void refetch()} />;
  if (!data) return <Skeleton />;
  return (
    <>
      {(["unfinished", "latest"] as const).map(
        (name) =>
          data[name].length > 0 && (
            <section key={name} aria-label={t(`shows.${name}`)}>
              <h2 className={heading}>{t(`shows.${name}`)}</h2>
              <PartList parts={data[name].slice(0, name === "latest" ? 20 : 5)} />
            </section>
          ),
      )}
      <h2 className={heading}>{t(kind === "book" ? "shows.yourBooks" : "shows.yourPodcasts")}</h2>
      {data.shows.length ? (
        <ShowGrid shows={data.shows} />
      ) : (
        <Empty text={t(kind === "book" ? "shows.emptyBooks" : "shows.emptyPodcasts")} />
      )}
    </>
  );
}

const isAddress = (text: string) => /^(https?|feed|itpc|podcast):\/\/\S+$/.test(text.trim());

export default function Podcasts() {
  const { t } = useTranslation();
  const [params, setParams] = useSearchParams();
  const query = params.get("q") ?? "";
  const [text, setText] = useState(query);
  const { open, opening } = useOpenShow();
  const found = useQuery({
    queryKey: ["shows", "search", query],
    queryFn: () => showsApi.searchPodcasts(query),
    enabled: query !== "",
    staleTime: 5 * 60 * 1000,
    retry: false,
  });
  return (
    <>
      <PageTitle>{t("shows.podcasts")}</PageTitle>
      <form
        className="mt-4 flex gap-2"
        onSubmit={(e) => {
          e.preventDefault();
          if (isAddress(text)) void open({ kind: "podcast", source: text.trim() });
          else setParams(text.trim() ? { q: text.trim() } : {});
        }}
      >
        <input
          type="search"
          aria-label={t("shows.search")}
          placeholder={t("shows.search")}
          className={`${field} w-full max-w-xl`}
          value={text}
          onChange={(e) => {
            setText(e.target.value);
            if (!e.target.value) setParams({});
          }}
        />
        <button type="submit" className={primaryButton} disabled={opening !== null}>
          {t(isAddress(text) ? "shows.openFeed" : "shows.find")}
        </button>
      </form>
      {query === "" ? (
        <ShelfView kind="podcast" />
      ) : found.isError ? (
        <ErrorState error={toApiError(found.error)} retry={() => void found.refetch()} />
      ) : !found.data ? (
        <Skeleton />
      ) : (
        <>
          <h2 className={heading}>{t("shows.results")}</h2>
          {found.data.length ? <ShowGrid shows={found.data} /> : <Empty text={t("shows.nothing")} />}
        </>
      )}
    </>
  );
}
