import { useQueryClient } from "@tanstack/react-query";
import { useEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { useNavigate } from "react-router";
import { api, toApiError, type ImportItem, type ImportJob } from "../lib/api";
import { parseLink } from "../lib/links";
import { Cover } from "../components/Cover";
import { Empty } from "../components/PageState";
import { PageTitle, primaryButton, secondaryButton } from "../components/ui";
import { VirtualList } from "../components/VirtualList";
import { toast } from "../stores/ui";

const GROUPS = ["unsure", "missing", "sure"] as const;
const control = "h-9 rounded-control border border-hairline-control bg-bg-base px-3 text-[13px]";

/** A playlist from a file or a link: matched, looked over, then saved. */
export default function Import() {
  const { t } = useTranslation();
  const navigate = useNavigate();
  const client = useQueryClient();
  const [job, setJob] = useState<ImportJob | null>(null);
  const [name, setName] = useState("");
  const [link, setLink] = useState("");
  const [busy, setBusy] = useState(false);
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
    api.currentImport().then((left) => left && show(left), () => {});
    return () => void (running.current = false);
  }, []);

  const bringIn = async (start: () => Promise<ImportJob>) => {
    setBusy(true);
    try {
      show(await start());
    } catch (error) {
      fail(error);
    } finally {
      setBusy(false);
    }
  };

  const fromFile = (file: File | undefined) => file && void bringIn(async () => api.importFile(file.name, await file.text()));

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

  const items = job?.items ?? [];
  const done = items.filter((x) => x.status !== "pending").length;
  const chosen = items.filter((x) => x.choice !== null).length;
  const shown = items.flatMap((item, index) => (item.status === group ? [{ item, index }] : []));

  return (
    <>
      <PageTitle>{t("import.title")}</PageTitle>
      <p className="mt-1 max-w-xl text-[13px] text-fg-tertiary">{t("import.hint")}</p>
      <div className="my-4 flex flex-wrap items-center gap-2">
        <label className={`${secondaryButton} cursor-pointer`}>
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
        <form
          className="flex gap-2"
          onSubmit={(e) => {
            e.preventDefault();
            fromLink();
          }}
        >
          <input
            aria-label={t("import.link")}
            placeholder={t("import.link")}
            className={`${control} w-72`}
            value={link}
            onChange={(e) => setLink(e.target.value)}
          />
          <button type="submit" className={secondaryButton} disabled={busy || !link.trim()}>
            {t("import.fetch")}
          </button>
        </form>
      </div>
      {job && (
        <>
          <div className="mb-3 flex flex-wrap items-center gap-2">
            <span aria-live="polite" className="text-[13px] text-fg-secondary">
              {t("import.progress", { done, total: items.length })}
            </span>
            {done < items.length && (
              <button
                type="button"
                className={secondaryButton}
                onClick={() => (matching ? void (running.current = false) : void match(job.id))}
              >
                {t(matching ? "import.pause" : "import.match")}
              </button>
            )}
          </div>
          <div className="mb-3 flex flex-wrap items-center gap-2">
            <input aria-label={t("import.name")} className={control} value={name} onChange={(e) => setName(e.target.value)} />
            <button type="button" className={primaryButton} disabled={!chosen || !name.trim() || matching} onClick={() => void save()}>
              {t("import.save", { count: chosen })}
            </button>
            <button
              type="button"
              className={secondaryButton}
              onClick={() => api.discardImport().then(() => show(null), fail)}
            >
              {t("import.discard")}
            </button>
          </div>
          <div className="mb-2 flex gap-2">
            {GROUPS.map((g) => (
              <button
                key={g}
                type="button"
                aria-pressed={group === g}
                className={`${secondaryButton} aria-pressed:bg-overlay-selected`}
                onClick={() => setGroup(g)}
              >
                {t(`import.${g}`, { count: items.filter((x) => x.status === g).length })}
              </button>
            ))}
          </div>
          {shown.length === 0 ? (
            <Empty text={t("import.none")} />
          ) : (
            <VirtualList
              count={shown.length}
              rowHeight={56}
              row={(i) => <Row {...shown[i]} choose={choose} />}
            />
          )}
        </>
      )}
    </>
  );
}

function Row({ item, index, choose }: { item: ImportItem; index: number; choose: (index: number, choice: number | null) => void }) {
  const { t } = useTranslation();
  const picked = item.choice === null ? undefined : item.candidates[item.choice];
  return (
    <div className="flex h-14 items-center gap-3 px-2">
      <Cover url={picked?.thumbnailUrl} size={40} alt="" />
      <span className="min-w-0 flex-1">
        <span className="block truncate">{item.title}</span>
        <span className="block truncate text-[12px] text-fg-tertiary">{item.artists.join(", ")}</span>
      </span>
      {item.candidates.length > 0 && (
        <select
          aria-label={t("import.choice", { title: item.title })}
          className={`${control} w-1/2 min-w-0`}
          value={item.choice ?? ""}
          onChange={(e) => choose(index, e.target.value === "" ? null : Number(e.target.value))}
        >
          <option value="">{t("import.skip")}</option>
          {item.candidates.map((track, i) => (
            <option key={track.videoId} value={i}>
              {`${track.title} · ${track.artists.join(", ")} · ${Math.floor(track.durationSec / 60)}:${String(track.durationSec % 60).padStart(2, "0")}`}
            </option>
          ))}
        </select>
      )}
    </div>
  );
}
