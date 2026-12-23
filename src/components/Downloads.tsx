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
} from "../lib/downloads";
import { updateSettings, useSettings } from "../stores/settings";
import { toast } from "../stores/ui";
import CloseIcon from "../assets/icons/close.svg?react";
import DownloadIcon from "../assets/icons/download.svg?react";
import DownloadedIcon from "../assets/icons/downloaded.svg?react";
import OfflineIcon from "../assets/icons/offline.svg?react";
import WarningIcon from "../assets/icons/warning.svg?react";
import { Empty } from "./PageState";
import { PlayButtons, TrackList } from "./TrackList";
import { IconButton, secondaryButton } from "./ui";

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
      {kept ? <DownloadedIcon className="size-3.5" /> : <DownloadIcon className="size-3.5" />}
      {t(kept ? "downloads.kept" : "downloads.keep")}
      {kept && done < wanted.length && (
        <span className="text-fg-secondary">{t("downloads.progress", { done, total: wanted.length })}</span>
      )}
    </button>
  );
}

export function OfflineNotice() {
  const { t } = useTranslation();
  const offline = useDownloads((s) => s.offline);
  if (!offline) return null;
  return (
    <p role="status" className="flex items-center gap-2 border-t border-hairline-subtle px-5 py-1.5 text-[13px] text-fg-secondary">
      <OfflineIcon className="size-3.5" />
      {t("downloads.offline")}
    </p>
  );
}

function Unfinished({ download }: { download: Download }) {
  const { t } = useTranslation();
  const act = useDownloadAction();
  const { track, state } = download;
  const failed = state === "failed";
  return (
    <li className="flex h-12 items-center gap-3 px-2">
      <span className="min-w-0 flex-1 truncate">
        {track.title} <span className="text-fg-secondary">{track.artists.join(", ")}</span>
      </span>
      <span
        className={`text-[13px] ${failed ? "text-status-error" : "text-fg-secondary"}`}
        title={download.error ?? undefined}
      >
        {failed
          ? t("downloads.failed")
          : download.bytes
            ? `${percentOf(download)}% · ${formatBytes(download.total ?? 0)}`
            : t("downloads.waiting")}
      </span>
      {!download.byList && (
        <IconButton
          label={`${t("downloads.remove")}: ${track.title}`}
          onClick={() => void act(downloadsApi.remove([track.videoId]))}
        >
          <CloseIcon className="size-4" />
        </IconButton>
      )}
    </li>
  );
}

/** The Library's Downloads tab. */
export function DownloadsTab() {
  const { t } = useTranslation();
  const act = useDownloadAction();
  const { downloads, order } = useDownloads();
  const paused = useSettings((s) => s.downloadsPaused);
  const all = order.map((id) => downloads[id]);
  const done = all.filter((d) => d.state === "done").map((d) => d.track);
  const active = all.filter((d) => d.state !== "done").reverse();
  if (!all.length) return <Empty text={t("downloads.empty")} />;
  const remove = (track: Track) => {
    if (downloads[track.videoId]?.byList) toast(t("downloads.byList", { title: track.title }));
    void act(downloadsApi.remove([track.videoId]));
  };
  return (
    <>
      <div className="my-4 flex flex-wrap gap-2">
        <PlayButtons tracks={done} />
        {active.some((d) => d.state === "waiting") && (
          <button
            type="button"
            className={secondaryButton}
            onClick={() => void act(updateSettings({ downloadsPaused: !paused }))}
          >
            {t(paused ? "downloads.resume" : "downloads.pause")}
          </button>
        )}
        {active.some((d) => d.state === "failed") && (
          <button type="button" className={secondaryButton} onClick={() => void act(downloadsApi.retry(null))}>
            {t("downloads.retry")}
          </button>
        )}
      </div>
      {active.length > 0 && (
        <section aria-label={t("downloads.active")} className="mb-4 rounded-surface border border-hairline-subtle">
          <ul className="max-h-60 overflow-y-auto">
            {active.map((download) => (
              <Unfinished key={download.track.videoId} download={download} />
            ))}
          </ul>
        </section>
      )}
      <TrackList tracks={done} onRemove={remove} />
    </>
  );
}

/** Megabytes the song cache may take. */
const LIMITS = [0, 512, 1024, 2048, 5120, 10240];

export function DownloadSettings() {
  const { t } = useTranslation();
  const act = useDownloadAction();
  const dir = useSettings((s) => s.downloadDir);
  const limit = useSettings((s) => s.songCacheMb);
  const state = useDownloads();
  const [sure, setSure] = useState(false);
  const usage = useQuery({
    // Asked again whenever something is downloaded or deleted.
    queryKey: ["downloads-usage", state.order.length, state.playable, dir, limit],
    queryFn: () => downloadsApi.usage().catch(() => null),
    staleTime: 0,
  }).data;
  const choose = async () => {
    const folder = await downloadsApi.pickFolder();
    if (folder) await updateSettings({ downloadDir: folder });
  };
  const options = LIMITS.includes(limit) ? LIMITS : [...LIMITS, limit].sort((a, b) => a - b);
  return (
    <div className="mt-3 max-w-xl">
      {usage && (
        <p>
          {t("downloads.used", { downloads: formatBytes(usage.downloads), cache: formatBytes(usage.cache) })}
        </p>
      )}
      <p className="mt-3 text-fg-secondary">
        {t("downloads.folder")}: <span className="font-mono text-[12px]">{usage?.dir ?? dir}</span>
      </p>
      <p className="text-[13px] text-fg-secondary">{t("downloads.folderHint")}</p>
      <div className="mt-2 flex flex-wrap gap-2">
        <button type="button" className={secondaryButton} onClick={() => void act(choose())}>
          {t("downloads.choose")}
        </button>
        {dir && (
          <button type="button" className={secondaryButton} onClick={() => void act(updateSettings({ downloadDir: "" }))}>
            {t("downloads.reset")}
          </button>
        )}
        <button
          type="button"
          className={secondaryButton}
          disabled={!state.order.length && !state.lists.length}
          onClick={() => setSure(true)}
        >
          {t("downloads.clear")}
        </button>
      </div>
      {sure && (
        <div role="alert" className="mt-2 flex items-center gap-2">
          <span>{t("downloads.sure", { size: formatBytes(usage?.downloads ?? 0) })}</span>
          <button
            type="button"
            className={secondaryButton}
            onClick={() => {
              setSure(false);
              void act(downloadsApi.clear());
            }}
          >
            {t("downloads.yes")}
          </button>
          <button type="button" className={secondaryButton} onClick={() => setSure(false)}>
            {t("downloads.no")}
          </button>
        </div>
      )}
      <label className="mt-4 flex items-center gap-2">
        {t("downloads.cache")}
        <select
          className="h-9 rounded-control border border-hairline-control bg-bg-base px-2 text-[13px]"
          value={limit}
          onChange={(e) => void act(updateSettings({ songCacheMb: Number(e.target.value) }))}
        >
          {options.map((mb) => (
            <option key={mb} value={mb}>
              {mb ? formatBytes(mb * 1024 * 1024) : t("downloads.cacheOff")}
            </option>
          ))}
        </select>
        <button
          type="button"
          className={secondaryButton}
          disabled={!usage?.cache}
          onClick={() => void act(downloadsApi.clearCache())}
        >
          {t("downloads.clearCache")}
        </button>
      </label>
      <p className="mt-1 text-[13px] text-fg-secondary">{t("downloads.cacheHint")}</p>
    </div>
  );
}
