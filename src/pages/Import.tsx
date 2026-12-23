import { useQueryClient } from "@tanstack/react-query";
import { useEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { useNavigate } from "react-router";
import CheckIcon from "../assets/icons/check.svg?react";
import LinkIcon from "../assets/icons/link.svg?react";
import PauseIcon from "../assets/icons/pause.svg?react";
import PlayIcon from "../assets/icons/play.svg?react";
import PlaylistIcon from "../assets/icons/playlist.svg?react";
import SpotifyIcon from "../assets/icons/spotify-link.svg?react";
import StatsIcon from "../assets/icons/stats.svg?react";
import { api, toApiError, type ImportItem, type ImportJob } from "../lib/api";
import { parseLink } from "../lib/links";
import { Cover } from "../components/Cover";
import { ImportHistory } from "../components/History";
import { Empty } from "../components/PageState";
import { Spotify } from "../components/Spotify";
import { formatTime } from "../lib/formatTime";
import { caps, chip, input, PageTitle, primaryButton, Row as Bring, secondaryButton, select, smallButton } from "../components/ui";
import { VirtualList } from "../components/VirtualList";
import { toast } from "../stores/ui";

const GROUPS = ["unsure", "missing", "sure"] as const;
const SOURCES = [
  ["spotify", SpotifyIcon],
  ["file", PlaylistIcon],
  ["link", LinkIcon],
  ["history", StatsIcon],
] as const;

/** A playlist from a file or a link: matched, looked over, then saved. */
export default function Import() {
  const { t } = useTranslation();
  const navigate = useNavigate();
  const client = useQueryClient();
  const [job, setJob] = useState<ImportJob | null>(null);
  const [name, setName] = useState("");
  const [link, setLink] = useState("");
  const [busy, setBusy] = useState(false);
  const [source, setSource] = useState<(typeof SOURCES)[number][0]>("spotify");
  const [matching, setMatching] = useState(false);
  const [group, setGroup] = useState<(typeof GROUPS)[number]>("unsure");
  /** Cleared to stop the matching loop, which also ends with the page. */
  const running = useRef(false);
  const fail = (error: unknown) => toast(t(`error.${toApiError(error).code}`), "error");

  const show = (next: ImportJob | null) => {
    running.current = false;
    setMatching(false);
    setJob(next);
    setName(next?.name ?? "");
  };

  useEffect(() => {
    api.currentImport().then(
      (left) => left && show(left),
      () => {},
    );
    return () => void (running.current = false);
  }, []);

  const bringIn = async (start: () => Promise<ImportJob | null>) => {
    setBusy(true);
    try {
      const next = await start();
      if (next) show(next);
    } catch (error) {
      fail(error);
    } finally {
      setBusy(false);
    }
  };

  const fromFile = (file: File | undefined) =>
    file && void bringIn(async () => api.importFile(file.name, await file.text()));

  const fromLink = () => {
    const found = parseLink(link);
    if (found?.kind !== "playlist") return toast(t("import.badLink"), "error");
    void bringIn(() => api.importLink(found.id));
  };

  const match = async (id: string) => {
    running.current = true;
    setMatching(true);
    try {
      while (running.current) {
        const step = await api.importStep(id);
        if (!step) break;
        setJob((now) => now && { ...now, items: now.items.map((x, i) => (i === step.index ? step.item : x)) });
      }
    } catch (error) {
      // What was matched is kept; the button carries on from there.
      fail(error);
    }
    running.current = false;
    setMatching(false);
  };

  const choose = (index: number, choice: number | null) => {
    if (!job) return;
    setJob({ ...job, items: job.items.map((x, i) => (i === index ? { ...x, choice } : x)) });
    api.chooseImport(job.id, index, choice).catch(fail);
  };

  const save = async () => {
    if (!job) return;
    try {
      const playlist = await api.saveImport(job.id, name);
      await client.invalidateQueries({ queryKey: ["library"] });
      toast(t("import.saved", { name: playlist.name }));
      navigate(`/library/playlist/${playlist.id}`);
    } catch (error) {
      fail(error);
    }
  };

  const saveLists = async () => {
    if (!job) return;
    try {
      const added = await api.saveImportLists(job.id);
      await client.invalidateQueries({ queryKey: ["library"] });
      toast(t("import.savedAll", added));
      navigate("/library");
    } catch (error) {
      fail(error);
    }
  };

  const lists = job?.lists ?? [];
  const setList = (at: number, on: boolean) => {
    if (!job) return;
    const next = lists.map((list, i) => (i === at ? { ...list, on } : list));
    setJob({ ...job, lists: next });
    api
      .chooseImportLists(
        job.id,
        next.map((list) => list.on),
      )
      .catch(fail);
  };

  const wanted = (item: ImportItem) => !lists.length || !!item.places?.some((place) => lists[place.list]?.on);
  const all = job?.items ?? [];
  const items = all.filter(wanted);
  const done = items.filter((x) => x.status !== "pending").length;
  const chosen = items.filter((x) => x.choice !== null).length;
  const shown = all.flatMap((item, index) => (item.status === group && wanted(item) ? [{ item, index }] : []));

  const lines = job && (
    <div className="flex flex-col gap-6">
      <section aria-label={t("importPage.matching")}>
        <div className="mb-3 flex flex-wrap items-center gap-4">
          <div className="min-w-0 flex-1">
            <h2 aria-live="polite" className="font-display text-[19px] leading-tight font-bold tracking-[-0.02em]">
              {t("import.progress", { done, total: items.length })}
            </h2>
            <p className={`mt-1 ${caps}`}>{t("importPage.anytime")}</p>
          </div>
          {done < items.length && (
            <button type="button" className={smallButton} onClick={() => (matching ? void (running.current = false) : void match(job.id))}>
              {matching ? <PauseIcon className="size-3.5" /> : <PlayIcon className="size-3.5" />}
              {t(matching ? "import.pause" : "import.match")}
            </button>
          )}
        </div>
        <div aria-hidden className="h-1 bg-hairline-control">
          {/* Moved by its scale, so nothing is laid out again (ADR-0004). */}
          <div className="h-full origin-left bg-accent" style={{ transform: `scaleX(${items.length ? done / items.length : 0})` }} />
        </div>
      </section>
      {lists.length > 0 && (
        <fieldset disabled={matching} className="grid max-h-56 grid-cols-[repeat(auto-fill,minmax(260px,1fr))] gap-x-6 overflow-y-auto">
          <legend className={`mb-2 ${caps}`}>{t("import.lists")}</legend>
          {lists.map((list, at) => (
            <label key={at} className="flex min-w-0 items-center gap-2.5 py-1.5">
              <input type="checkbox" className="size-4 shrink-0 accent-(--k-accent-base)" checked={list.on} onChange={(e) => setList(at, e.target.checked)} />
              <span className="truncate">
                {t("import.listSize", {
                  name: list.kind === "playlist" ? list.name : t(`import.${list.kind}`),
                  count: all.filter((x) => x.places?.some((place) => place.list === at)).length,
                })}
              </span>
            </label>
          ))}
        </fieldset>
      )}
      <div className="flex flex-wrap gap-2">
        {GROUPS.map((g) => (
          <button key={g} type="button" aria-pressed={group === g} className={chip} onClick={() => setGroup(g)}>
            {t(`import.${g}`, { count: items.filter((x) => x.status === g).length })}
          </button>
        ))}
      </div>
      {shown.length === 0 ? (
        <Empty text={t("import.none")} />
      ) : (
        <div>
          <div aria-hidden className={`${cols} h-9 border-b border-hairline-subtle ${caps}`}>
            <span>{t("importPage.theirs")}</span>
            <span>{t("importPage.ours")}</span>
          </div>
          <VirtualList count={shown.length} rowHeight={64} row={(i) => <Row {...shown[i]} choose={choose} />} />
        </div>
      )}
      <div className="flex flex-wrap items-center justify-end gap-2.5">
        {!lists.length && (
          <input aria-label={t("import.name")} className={`mr-auto w-72 ${input}`} value={name} onChange={(e) => setName(e.target.value)} />
        )}
        <button type="button" className={secondaryButton} onClick={() => api.discardImport().then(() => show(null), fail)}>
          {t("import.discard")}
        </button>
        <button
          type="button"
          className={primaryButton}
          disabled={!chosen || (!lists.length && !name.trim()) || matching}
          onClick={() => void (lists.length ? saveLists() : save())}
        >
          <CheckIcon className="size-[18px]" />
          {t(lists.length ? "import.saveAll" : "import.save", { count: chosen })}
        </button>
      </div>
    </div>
  );

  return (
    <>
      <PageTitle>{t("importPage.title")}</PageTitle>
      <div role="group" aria-label={t("importPage.from")} className="grid grid-cols-[repeat(auto-fit,minmax(200px,1fr))] gap-3">
        {SOURCES.map(([id, Icon]) => (
          <button
            key={id}
            type="button"
            aria-pressed={source === id}
            className="flex h-[78px] items-center gap-4 rounded-surface border border-hairline-control px-5 text-left hover:bg-overlay-hover aria-pressed:border-accent [&[aria-pressed=true]>svg]:text-accent"
            onClick={() => setSource(id)}
          >
            <Icon aria-hidden className="size-6 shrink-0" />
            <span className="min-w-0">
              <span className="block truncate font-semibold">{t(`importPage.${id}`)}</span>
              <span className="block truncate text-[13px] text-fg-secondary">{t(`importPage.${id}About`)}</span>
            </span>
          </button>
        ))}
      </div>
      {source === "spotify" && (
        <div>
          <Bring title={t("import.spotify")} hint={t("import.spotifyHint")}>
            <button type="button" className={smallButton} disabled={busy} onClick={() => void bringIn(api.importSpotify)}>
              {t("importPage.zip")}
            </button>
          </Bring>
          <Spotify />
        </div>
      )}
      {source === "file" && (
        <Bring title={t("importPage.file")} hint={t("import.hint")}>
          <label className={`${smallButton} cursor-pointer focus-within:outline-2 focus-within:outline-accent`}>
            {t("import.file")}
            <input
              type="file"
              className="sr-only"
              accept=".m3u,.m3u8,.xspf,.csv,.json"
              disabled={busy}
              onChange={(e) => {
                fromFile(e.target.files?.[0]);
                e.target.value = "";
              }}
            />
          </label>
        </Bring>
      )}
      {source === "link" && (
        <form
          className="flex max-w-2xl gap-2.5"
          onSubmit={(e) => {
            e.preventDefault();
            fromLink();
          }}
        >
          <input aria-label={t("import.link")} placeholder={t("import.link")} className={`flex-1 ${input}`} value={link} onChange={(e) => setLink(e.target.value)} />
          <button type="submit" className={`${smallButton} !h-10`} disabled={busy || !link.trim()}>
            {t("import.fetch")}
          </button>
        </form>
      )}
      {source === "history" && <ImportHistory />}
      {lines}
    </>
  );
}

const cols = "grid grid-cols-2 items-center gap-6 px-2";

function Row({
  item,
  index,
  choose,
}: {
  item: ImportItem;
  index: number;
  choose: (index: number, choice: number | null) => void;
}) {
  const { t } = useTranslation();
  const picked = item.choice === null ? undefined : item.candidates[item.choice];
  return (
    <div className={`${cols} h-16 border-b border-hairline-subtle`}>
      <span className="min-w-0">
        <span className="block truncate font-semibold">{item.title}</span>
        <span className="block truncate text-[13px] text-fg-secondary">{item.artists.join(", ")}</span>
      </span>
      <span className="flex min-w-0 items-center gap-3">
        <Cover url={picked?.thumbnailUrl} size={42} alt="" />
        {item.candidates.length > 0 ? (
          <select
            aria-label={t("import.choice", { title: item.title })}
            className={`${select} flex-1`}
            value={item.choice ?? ""}
            onChange={(e) => choose(index, e.target.value === "" ? null : Number(e.target.value))}
          >
            <option value="">{t("import.skip")}</option>
            {item.candidates.map((track, i) => (
              <option key={track.videoId} value={i}>
                {[track.title, track.artists.join(", "), formatTime(track.durationSec)].join(" · ")}
              </option>
            ))}
          </select>
        ) : (
          <span className="text-fg-secondary">{t(item.status === "pending" ? "importPage.waiting" : "importPage.notFound")}</span>
        )}
      </span>
    </div>
  );
}
