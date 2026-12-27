import { keepPreviousData, useQuery } from "@tanstack/react-query";
import { useState } from "react";
import { useTranslation } from "react-i18next";
import { useSearchParams } from "react-router";
import { AskedSection, Pages } from "../components/Asked";
import { Empty, ErrorState, Skeleton } from "../components/PageState";
import { ShowGrid } from "../components/ShowGrid";
import { chip, moreLink, PageTitle, SearchField, SectionTitle, select, smallButton } from "../components/ui";
import { toApiError } from "../lib/api";
import { showsApi, type BookOrder } from "../lib/shows";
import { ShelfView } from "./Podcasts";

/** LibriVox's own numbers, and what the languages are called in code. */
const LANGUAGES: Record<string, number> = {
  en: 1,
  zh: 14,
  nl: 19,
  fi: 22,
  fr: 2,
  de: 3,
  el: 26,
  he: 27,
  hi: 72,
  hu: 28,
  it: 4,
  ja: 35,
  ko: 38,
  la: 39,
  pl: 51,
  pt: 52,
  ru: 54,
  es: 5,
  sv: 58,
  uk: 62,
  vi: 98,
};
const GENRES: [number, string, string][] = [
  [1, "Thiếu nhi", "Children's fiction"],
  [3, "Phiêu lưu", "Adventure"],
  [4, "Hy Lạp và La Mã cổ", "Greek and Latin classics"],
  [5, "Tội phạm, bí ẩn", "Crime and mystery"],
  [22, "Trinh thám", "Detective stories"],
  [11, "Thần thoại, cổ tích", "Myths and fairy tales"],
  [16, "Kinh dị", "Horror"],
  [30, "Khoa học viễn tưởng", "Science fiction"],
  [55, "Kỳ ảo", "Fantasy"],
  [18, "Lịch sử (tiểu thuyết)", "Historical fiction"],
  [19, "Hài", "Humour"],
  [24, "Kịch", "Plays"],
  [25, "Thơ", "Poetry"],
  [27, "Tình cảm", "Romance"],
  [31, "Truyện ngắn", "Short stories"],
  [80, "Tiểu sử, tự truyện", "Biography"],
  [87, "Lịch sử", "History"],
  [98, "Triết học", "Philosophy"],
  [102, "Tôn giáo", "Religion"],
  [103, "Khoa học", "Science"],
];

const ENGLISH = LANGUAGES.en;
const SHORT = 12;
/** A page is 40 books, less the few that LibriVox gave no number. */
const FULL = 30;
const ORDERS = ["popular", "recent"] as const;

const useBookList = (order: BookOrder, language: number, page = 1, enabled = true) =>
  useQuery({
    queryKey: ["shows", "bookList", order, language, page],
    queryFn: () => showsApi.bookList(order, language, page),
    staleTime: 60 * 60 * 1000,
    enabled,
    retry: false,
  });

/** The one chosen, else the interface's where there are books enough, else English. Undefined until that is known. */
function useBookLanguage(chosen: number) {
  const { i18n } = useTranslation();
  const own = LANGUAGES[i18n.language] ?? ENGLISH;
  const unsure = !chosen && own !== ENGLISH;
  const { data, isError } = useBookList("popular", own, 1, unsure);
  if (!unsure) return chosen || ENGLISH;
  if (isError) return own;
  return data && (data.length >= SHORT ? own : ENGLISH);
}

/** The start of one list, or with `page` all of it. */
function BookList({ order, language, name, page, change }: { order: BookOrder; language?: number; name: string; page?: number; change: (next: Record<string, string>) => void }) {
  const { t } = useTranslation();
  const found = useBookList(order, language ?? 0, page, language !== undefined);
  const title = t(order === "popular" ? "showsPage.popularBooks" : "showsPage.recentBooks", { language: name });
  return (
    <AskedSection
      title={title}
      asked={found}
      cards
      more={
        <button type="button" className={moreLink} aria-label={page ? undefined : t("searchPage.allOf", { name: title })} onClick={() => change({ list: page ? "" : order })}>
          {t(page ? "stations.overview" : "artist.showAll")}
        </button>
      }
    >
      {(books) => (
        <>
          <ShowGrid shows={page ? books : books.slice(0, SHORT)} />
          {page && <Pages page={page - 1} last={books.length < FULL} busy={found.isFetching} turn={(by) => change({ page: String(page + by) })} />}
        </>
      )}
    </AskedSection>
  );
}

export default function Audiobooks() {
  const { t, i18n } = useTranslation();
  const [params, setParams] = useSearchParams();
  const query = params.get("q") ?? "";
  const genre = Number(params.get("genre") ?? 0);
  const language = Number(params.get("language") ?? 0);
  const page = Number(params.get("page") ?? 1);
  const [text, setText] = useState(query);
  // A language alone is not a search: it changes the two lists.
  const looking = query !== "" || genre > 0;
  const list = ORDERS.find((order) => order === params.get("list"));
  const shown = useBookLanguage(language);
  const found = useQuery({
    queryKey: ["shows", "books", query, genre, language, page],
    queryFn: () => showsApi.searchBooks(query, genre, language, page),
    enabled: looking,
    staleTime: 5 * 60 * 1000,
    placeholderData: keepPreviousData,
    retry: false,
  });
  const change = (next: Record<string, string>) => {
    const all = { ...Object.fromEntries(params), page: "1", ...next };
    setParams(
      Object.fromEntries(Object.entries(all).filter(([k, v]) => v && v !== "0" && !(k === "page" && v === "1"))),
    );
  };
  const names = new Intl.DisplayNames([i18n.language], { type: "language" });
  const languages = Object.entries(LANGUAGES)
    .map(([code, number]) => [number, names.of(code) ?? code] as const)
    .sort((a, b) => a[1].localeCompare(b[1], i18n.language));
  const nameOf = (number?: number) => languages.find(([n]) => n === number)?.[1] ?? "";
  const genres = GENRES.map(([n, vi, en]) => [n, i18n.language === "vi" ? vi : en] as const);
  return (
    <>
      <PageTitle
        meta={t("showsPage.librivox")}
        actions={
          <form
            className="flex w-full max-w-md gap-2.5"
            onSubmit={(e) => {
              e.preventDefault();
              change({ q: text.trim() });
            }}
          >
            <SearchField
              className="flex-1"
              aria-label={t("shows.searchBooks")}
              placeholder={t("shows.searchBooks")}
              value={text}
              onChange={(e) => {
                setText(e.target.value);
                if (!e.target.value) change({ q: "" });
              }}
            />
            <button type="submit" className={`${smallButton} !h-10`}>
              {t("shows.find")}
            </button>
          </form>
        }
      >
        {t("shows.books")}
      </PageTitle>
      <div className="flex flex-wrap items-start justify-between gap-4">
        <div role="group" aria-label={t("shows.genre")} className="flex min-w-[min(100%,360px)] flex-1 flex-wrap gap-2">
          {[[0, t("shows.any")] as const, ...genres].map(([number, label]) => (
            <button key={number} type="button" aria-pressed={genre === number} className={chip} onClick={() => change({ genre: String(number) })}>
              {label}
            </button>
          ))}
        </div>
        <select aria-label={t("shows.language")} className={`${select} shrink-0`} value={language} onChange={(e) => change({ language: e.target.value })}>
          <option value={0}>{`${t("shows.language")}: ${t("shows.any")}`}</option>
          {languages.map(([number, label]) => (
            <option key={number} value={number}>
              {label}
            </option>
          ))}
        </select>
      </div>
      {!looking && list ? (
        <BookList order={list} language={shown} name={nameOf(shown)} page={page} change={change} />
      ) : !looking ? (
        <>
          <ShelfView kind="book" />
          {ORDERS.map((order) => (
            <BookList key={order} order={order} language={shown} name={nameOf(shown)} change={change} />
          ))}
        </>
      ) : found.isError ? (
        <ErrorState error={toApiError(found.error)} retry={() => void found.refetch()} />
      ) : !found.data ? (
        <Skeleton />
      ) : (
        <section aria-label={t("shows.results")}>
          <SectionTitle>{t("shows.results")}</SectionTitle>
          {found.data.length ? <ShowGrid shows={found.data} /> : <Empty text={t("shows.nothing")} />}
          <Pages page={page - 1} last={!found.data.length} busy={found.isFetching} turn={(by) => change({ page: String(page + by) })} />
        </section>
      )}
    </>
  );
}
