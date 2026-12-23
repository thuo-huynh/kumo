/** Everything the user sees of downloads: marks, buttons, the Library tab and Settings. */
import { useQuery } from "@tanstack/react-query";
import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { toApiError, type Track } from "../lib/api";
import {
  canDownload,
  downloadsApi,
  formatBytes,
  loadDownloads,
  needsNetwork,
  useDownloads,
  type Download,
  type Usage,
} from "../lib/downloads";
import { updateSettings, useSettings } from "../stores/settings";
import { toast } from "../stores/ui";
import CloseIcon from "../assets/icons/close.svg?react";
import DownloadIcon from "../assets/icons/download.svg?react";
import DownloadedIcon from "../assets/icons/downloaded.svg?react";
import PauseIcon from "../assets/icons/pause.svg?react";
import RefreshIcon from "../assets/icons/refresh.svg?react";
import OfflineIcon from "../assets/icons/offline.svg?react";
import WarningIcon from "../assets/icons/warning.svg?react";
import { Cover } from "./Cover";
import { Empty } from "./PageState";
import { PlayButtons, TrackList } from "./TrackList";
import { caps, Confirm, IconButton, mono, Row, secondaryButton, SectionTitle, select, smallButton, Switch } from "./ui";

/** Does it, shows what changed, and says so when it fails. */
export function useDownloadAction() {
  const { t } = useTranslation();
  return (action: Promise<unknown>) =>
    action.then(loadDownloads, (error) => toast(t(`error.${toApiError(error).code}`), "error"));
}

const percentOf = ({ bytes, total }: Download) => (total ? Math.floor((bytes / total) * 100) : 0);

/** Nothing for a Track that is not downloaded and can play. */
export function DownloadMark({ track }: { track: Track }) {
  const { t } = useTranslation();
  const download = useDownloads((s) => s.downloads[track.videoId]);
  const stuck = useDownloads((s) => needsNetwork(track, s));
  const mark = (label: string, icon: React.ReactNode, tone = "text-fg-secondary") => (
    <span role="img" aria-label={label} title={label} className={`shrink-0 ${tone}`}>
      {icon}
    </span>
  );
  if (stuck) return mark(t("downloads.needsNetwork"), <OfflineIcon className="size-3.5" />);
  if (!download) return null;
  if (download.state === "done") return mark(t("downloads.done"), <DownloadedIcon className="size-3.5" />, "text-accent");
  if (download.state === "failed")
    return mark(t("downloads.failed"), <WarningIcon className="size-3.5" />, "text-status-error");
  return mark(
    download.bytes ? t("downloads.getting", { percent: percentOf(download) }) : t("downloads.waiting"),
    <DownloadIcon className="size-3.5" />,
  );
}

/** Keeps an album or playlist offline, and follows it from then on. */
export function KeepButton({ owner, name, tracks }: { owner: string; name: string; tracks: Track[] }) {
  const { t } = useTranslation();
  const act = useDownloadAction();
  const kept = useDownloads((s) => s.lists.some((l) => l.owner === owner));
  const downloads = useDownloads((s) => s.downloads);
  const wanted = tracks.filter(canDownload);
  const done = wanted.filter((x) => downloads[x.videoId]?.state === "done").length;
  // A Catalog list is only seen to change here; a Library playlist is followed by Rust.
  const fresh = kept && !owner.startsWith("playlist:") && wanted.some((x) => !downloads[x.videoId]);
  useEffect(() => {
    if (fresh) void act(downloadsApi.keepList(owner, name, wanted));
    // Only when there is something new, not on every progress step.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [fresh, owner]);
  return (
    <button
      type="button"
      className={secondaryButton}
      aria-pressed={kept}
      title={t("downloads.keepHint")}
      disabled={!kept && !wanted.length}
      onClick={() => void act(kept ? downloadsApi.releaseList(owner) : downloadsApi.keepList(owner, name, wanted))}
    >
      {kept ? <DownloadedIcon className="size-[18px] text-accent" /> : <DownloadIcon className="size-[18px]" />}
      {t(kept ? "downloads.kept" : "downloads.keep")}
      {kept && done < wanted.length && (
        <span className="font-mono text-[13px] font-normal text-fg-secondary">{t("downloads.progress", { done, total: wanted.length })}</span>
      )}
    </button>
  );
}

export function OfflineNotice() {
  const { t } = useTranslation();
  const offline = useDownloads((s) => s.offline);
  if (!offline) return null;
  return (
    <p role="status" className="flex min-h-11 items-center gap-3 border-t border-hairline-subtle px-7 py-1.5 text-[14px] font-semibold text-fg-secondary">
      <OfflineIcon className="size-[18px]" />
      {t("downloads.offline")}
    </p>
  );
}

function Unfinished({ download }: { download: Download }) {
  const { t } = useTranslation();
  const act = useDownloadAction();
  const { track, state } = download;
  const failed = state === "failed";
  const percent = percentOf(download);
  return (
    <li className="flex h-16 items-center gap-4 border-b border-hairline-subtle">
      <Cover url={track.thumbnailUrl} size={44} alt="" />
      <div className="min-w-0 flex-1">
        <div className="truncate leading-[1.35] font-semibold">{track.title}</div>
        <div className="truncate text-[14px] leading-[1.35] text-fg-secondary">{track.artists.join(", ")}</div>
      </div>
      {failed ? (
        <span className="text-[14px] font-semibold text-status-error" title={download.error ?? undefined}>
          {t("downloads.failed")}
        </span>
      ) : download.bytes ? (
        <>
          {/* It moves by transform alone (ADR-0004). */}
          <span aria-hidden className="h-0.5 w-40 overflow-hidden bg-hairline-control max-[1199px]:w-24">
            <span className="block h-full origin-left bg-accent" style={{ transform: `scaleX(${percent / 100})` }} />
          </span>
          <span className={`w-32 text-right ${mono}`}>{`${percent}% · ${formatBytes(download.total ?? 0)}`}</span>
        </>
      ) : (
        <span className={caps}>{t("downloads.waiting")}</span>
      )}
      {!download.byList && (
        <IconButton label={`${t("downloads.remove")}: ${track.title}`} onClick={() => void act(downloadsApi.remove([track.videoId]))}>
          <CloseIcon className="size-4" />
        </IconButton>
      )}
    </li>
  );
}

const useAll = () => {
  const { downloads, order } = useDownloads();
  return order.map((id) => downloads[id]);
};

/** Pauses and goes on, or tries again, beside the title. */
export function PauseDownloads() {
  const { t } = useTranslation();
  const act = useDownloadAction();
  const all = useAll();
  const paused = useSettings((s) => s.downloadsPaused);
  return (
    <>
      {all.some((d) => d.state === "failed") && (
        <button type="button" className={secondaryButton} onClick={() => void act(downloadsApi.retry(null))}>
          <RefreshIcon aria-hidden className="size-[18px]" />
          {t("downloads.retry")}
        </button>
      )}
      {all.some((d) => d.state === "waiting") && (
        <button type="button" className={secondaryButton} onClick={() => void act(updateSettings({ downloadsPaused: !paused }))}>
          {paused ? <DownloadIcon aria-hidden className="size-[18px]" /> : <PauseIcon aria-hidden className="size-[18px]" />}
          {t(paused ? "downloads.resume" : "downloads.pause")}
        </button>
      )}
    </>
  );
}

/** Playlists and Albums that are kept offline as they change. */
function KeptLists() {
  const { t } = useTranslation();
  const act = useDownloadAction();
  const lists = useDownloads((s) => s.lists);
  if (!lists.length) return null;
  return (
    <section aria-label={t("downloads.lists")}>
      <SectionTitle>{t("downloads.lists")}</SectionTitle>
      <ul className="grid grid-cols-[repeat(auto-fill,minmax(260px,1fr))] gap-3.5">
        {lists.map(({ owner, name }) => (
          <li key={owner} className="flex h-[72px] items-center gap-3 border border-hairline-control px-4">
            <DownloadedIcon aria-hidden className="size-5 shrink-0 text-accent" />
            <span className="min-w-0 flex-1 truncate font-semibold">{name}</span>
            <Switch label={name} checked onChange={() => void act(downloadsApi.releaseList(owner))} />
          </li>
        ))}
      </ul>
    </section>
  );
}

/** The Library's Downloads tab. */
export function DownloadsTab() {
  const { t } = useTranslation();
  const act = useDownloadAction();
  const all = useAll();
  const byList = useDownloads((s) => s.downloads);
  const usage = useUsage();
  const done = all.filter((d) => d.state === "done").map((d) => d.track);
  const active = all.filter((d) => d.state !== "done").reverse();
  const remove = (track: Track) => {
    if (byList[track.videoId]?.byList) toast(t("downloads.byList", { title: track.title }));
    void act(downloadsApi.remove([track.videoId]));
  };
  return (
    <>
      {active.length > 0 && (
        <section aria-label={t("downloads.active")}>
          <SectionTitle>{t("downloads.active")}</SectionTitle>
          <ul className="-mt-[18px] max-h-[330px] overflow-y-auto">
            {active.map((download) => (
              <Unfinished key={download.track.videoId} download={download} />
            ))}
          </ul>
        </section>
      )}
      <KeptLists />
      {!all.length && <Empty text={t("downloads.empty")} icon={DownloadIcon} />}
      {done.length > 0 && (
        <section aria-label={t("tab.downloads")}>
          <SectionTitle more={usage && <span className={mono}>{formatBytes(usage.downloads)}</span>}>{t("tab.downloads")}</SectionTitle>
          <div className="mb-4 flex items-center gap-3">
            <PlayButtons tracks={done} />
          </div>
          <TrackList tracks={done} onRemove={remove} />
        </section>
      )}
    </>
  );
}

/** Megabytes the song cache may take. */
const LIMITS = [0, 512, 1024, 2048, 5120, 10240];

export function useUsage() {
  const dir = useSettings((s) => s.downloadDir);
  const limit = useSettings((s) => s.songCacheMb);
  const { order, playable } = useDownloads();
  return useQuery({
    // Asked again whenever something is downloaded or deleted.
    queryKey: ["downloads-usage", order.length, playable, dir, limit],
    queryFn: () => downloadsApi.usage().catch(() => null),
    staleTime: 0,
  }).data;
}

/** What Kumo keeps on the disk, by kind. */
function Storage({ usage }: { usage: Usage }) {
  const { t } = useTranslation();
  const parts = [
    [t("settings.sizeDownloads"), usage.downloads, "bg-accent"],
    [t("downloads.cache"), usage.cache, "bg-accent/55"],
    [t("settings.covers"), usage.covers, "bg-fg-secondary"],
  ] as const;
  const total = parts.reduce((sum, [, size]) => sum + size, 0);
  return (
    <div className="py-4">
      <p className="font-display text-[32px] leading-none font-extrabold tracking-[-0.03em]">{t("settings.total", { size: formatBytes(total) })}</p>
      <div aria-hidden className="mt-4 flex h-3.5 gap-0.5 overflow-hidden rounded-full bg-overlay-hover">
        {parts.map(([name, size, tone]) => size > 0 && <span key={name} className={tone} style={{ width: `${(size / total) * 100}%`, minWidth: 3 }} />)}
      </div>
      <dl className="mt-3 flex flex-wrap gap-x-6 gap-y-1.5 text-[14px]">
        {parts.map(([name, size, tone]) => (
          <div key={name} className="flex items-center gap-2">
            <span aria-hidden className={`size-2.5 rounded-full ${tone}`} />
            <dt className="text-fg-secondary">{name}</dt>
            <dd className="font-mono text-[13px]">{formatBytes(size)}</dd>
          </div>
        ))}
      </dl>
    </div>
  );
}

export function DownloadSettings() {
  const { t } = useTranslation();
  const act = useDownloadAction();
  const dir = useSettings((s) => s.downloadDir);
  const limit = useSettings((s) => s.songCacheMb);
  const { order, lists } = useDownloads();
  const [sure, setSure] = useState(false);
  const usage = useUsage();
  const choose = async () => {
    const folder = await downloadsApi.pickFolder();
    if (folder) await updateSettings({ downloadDir: folder });
  };
  const options = LIMITS.includes(limit) ? LIMITS : [...LIMITS, limit].sort((a, b) => a - b);
  return (
    <>
      {usage && <Storage usage={usage} />}
      <Row
        title={t("downloads.folder")}
        hint={
          <>
            <span className="block font-mono text-[13px] break-all">{usage?.dir ?? dir}</span>
            {t("downloads.folderHint")}
          </>
        }
      >
        <div className="flex flex-wrap gap-2">
          <button type="button" className={smallButton} onClick={() => void act(choose())}>
            {t("downloads.choose")}
          </button>
          {dir && (
            <button type="button" className={smallButton} onClick={() => void act(updateSettings({ downloadDir: "" }))}>
              {t("downloads.reset")}
            </button>
          )}
        </div>
      </Row>
      <Row title={t("downloads.cache")} hint={t("downloads.cacheHint")}>
        <div className="flex flex-wrap gap-2">
          <select
            aria-label={t("downloads.cache")}
            className={select}
            value={limit}
            onChange={(e) => void act(updateSettings({ songCacheMb: Number(e.target.value) }))}
          >
            {options.map((mb) => (
              <option key={mb} value={mb}>
                {mb ? formatBytes(mb * 1024 * 1024) : t("downloads.cacheOff")}
              </option>
            ))}
          </select>
          <button type="button" className={`${smallButton} !h-10`} disabled={!usage?.cache} onClick={() => void act(downloadsApi.clearCache())}>
            {t("downloads.clearCache")}
          </button>
        </div>
      </Row>
      <Row title={t("tab.downloads")}>
        <button type="button" className={smallButton} disabled={!order.length && !lists.length} onClick={() => setSure(true)}>
          {t("downloads.clear")}
        </button>
      </Row>
      <Confirm
        open={sure}
        title={t("downloads.clear")}
        body={t("downloads.sure", { size: formatBytes(usage?.downloads ?? 0) })}
        action={t("downloads.yes")}
        onClose={() => setSure(false)}
        onConfirm={() => void act(downloadsApi.clear())}
      />
    </>
  );
}
