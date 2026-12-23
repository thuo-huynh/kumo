import { useState } from "react";
import { useTranslation } from "react-i18next";
import { useParams, useSearchParams } from "react-router";
import { toApiError } from "../lib/api";
import {
  inAlbumOrder,
  localAlbums,
  localApi,
  localArtists,
  localDirs,
  playable,
  useLocal,
  type Local as LocalData,
  type LocalFile,
} from "../lib/local";
import { lengthOf } from "../lib/length";
import { useLibraryMutation } from "../lib/queries";
import { Grid } from "../components/Card";
import { CollectionHeader } from "../components/CollectionHeader";
import { ExportMenu } from "../components/ExportMenu";
import { Empty, ErrorState, Skeleton } from "../components/PageState";
import { PlayButtons, TrackList } from "../components/TrackList";
import { caps, chip, IconButton, mono, primaryButton, SearchField, secondaryButton } from "../components/ui";
import CloseIcon from "../assets/icons/close.svg?react";
import FolderIcon from "../assets/icons/folder.svg?react";
import RefreshIcon from "../assets/icons/refresh.svg?react";

const tracksOf = (files: LocalFile[]) => files.map((f) => f.track);

/** Artists, each leading to their Tracks. */
function Artists({ files }: { files: LocalFile[] }) {
  const { t } = useTranslation();
  const [params, setParams] = useSearchParams();
  const groups = localArtists(files);
  const open = groups.find(([name]) => name === params.get("name"));
  if (open) return <Listed title={open[0]} files={inAlbumOrder(open[1])} />;
  return (
    <ul className="-mx-3">
      {groups.map(([name, theirs]) => (
        <li key={name}>
          <button
            type="button"
            className="flex h-14 w-full items-center gap-4 rounded-surface px-3 text-left hover:bg-overlay-hover"
            onClick={() => setParams((p) => ({ ...Object.fromEntries(p), name }))}
          >
            <span className="min-w-0 flex-1 truncate text-[14px] font-semibold">{name}</span>
            <span className={mono}>{t("track.count", { count: theirs.length })}</span>
          </button>
        </li>
      ))}
    </ul>
  );
}

function Listed({ title, files }: { title?: string; files: LocalFile[] }) {
  const tracks = tracksOf(files);
  return (
    <div className="flex flex-col gap-4">
      {title && <h2 className="font-display text-[22px] font-bold tracking-[-0.02em]">{title}</h2>}
      <div className="flex items-center gap-3">
        <PlayButtons tracks={tracks} />
      </div>
      <TrackList tracks={tracks} />
    </div>
  );
}

const VIEWS = {
  albums: ({ files }: { files: LocalFile[] }) => <Grid items={localAlbums(files).map((a) => ({ type: "album", ...a }))} />,
  artists: Artists,
  files: ({ files }: { files: LocalFile[] }) => (
    <Listed files={playable(files).sort((a, b) => a.track.title.localeCompare(b.track.title))} />
  ),
};

/** Adds a folder and scans them all again. */
export function LocalActions() {
  const { t } = useTranslation();
  const { data } = useLocal();
  const [busy, setBusy] = useState(false);
  const add = useLibraryMutation(localApi.addFolder);
  const rescan = useLibraryMutation(localApi.rescan);
  const run = (action: () => Promise<unknown>) => {
    setBusy(true);
    void action()
      .catch(() => {})
      .finally(() => setBusy(false));
  };
  return (
    <>
      {!!data?.folders.length && (
        <button type="button" className={secondaryButton} disabled={busy} onClick={() => run(() => rescan.mutateAsync(undefined))}>
          <RefreshIcon aria-hidden className="size-[18px]" />
          {t(busy ? "local.scanning" : "local.rescan")}
        </button>
      )}
      <button type="button" className={primaryButton} disabled={busy} onClick={() => run(() => add.mutateAsync(undefined))}>
        <FolderIcon aria-hidden className="size-[18px]" />
        {t("local.add")}
      </button>
    </>
  );
}

/** The folders that were added, and what the scan could not read. */
function Folders({ data }: { data: LocalData }) {
  const { t } = useTranslation();
  const remove = useLibraryMutation(localApi.removeFolder);
  const broken = data.files.filter((f) => f.error);
  return (
    <div>
      <ul aria-label={t("local.folders")} className="flex flex-wrap gap-2.5">
        {data.folders.map((folder) => (
          <li key={folder.path} className="flex h-[42px] max-w-full items-center gap-2.5 rounded-control border border-hairline-control pr-0.5 pl-4">
            <FolderIcon aria-hidden className="size-4 shrink-0 text-fg-secondary" />
            <span className="truncate font-mono text-[12px]">{folder.path}</span>
            {folder.missing && <span className="shrink-0 text-[13px] font-semibold text-status-error">{t("local.missing")}</span>}
            <IconButton label={t("local.removeFolder", { path: folder.path })} onClick={() => remove.mutate(folder.path)}>
              <CloseIcon className="size-4" />
            </IconButton>
          </li>
        ))}
      </ul>
      {broken.length > 0 && (
        <details className="mt-3 text-[13px]">
          <summary className="font-semibold text-status-error">{t("local.broken", { count: broken.length })}</summary>
          <ul className="mt-2 max-h-48 overflow-y-auto text-fg-secondary select-text">
            {broken.map((f) => (
              <li key={f.path}>
                <span className="font-mono text-[12px]">{f.path}</span> <span>{f.error}</span>
              </li>
            ))}
          </ul>
        </details>
      )}
    </div>
  );
}

/** The Library's tab of music files on this computer. */
export function LocalTab() {
  const { t } = useTranslation();
  const [params, setParams] = useSearchParams();
  const { data, error, refetch } = useLocal();
  const [filter, setFilter] = useState("");
  if (error) return <ErrorState error={toApiError(error)} retry={() => void refetch()} />;
  if (!data) return <Skeleton />;
  // One of `dir`, or all of them.
  const dirs = localDirs(data.files);
  const dir = dirs.find(([name]) => name === params.get("dir"));
  const asked = params.get("view") ?? "albums";
  const view = (asked in VIEWS ? asked : "albums") as keyof typeof VIEWS;
  const View = VIEWS[view];
  const wanted = filter.trim().toLocaleLowerCase();
  const files = (dir ? dir[1] : data.files).filter((f) =>
    [f.track.title, ...f.track.artists, f.track.album?.title].join(" ").toLocaleLowerCase().includes(wanted),
  );
  const go = (change: { view?: string; dir?: string }) => {
    const next = { view, ...(dir && { dir: dir[0] }), ...change };
    setParams(next.dir ? next : { view: next.view }, { replace: true });
  };
  const place = "flex h-11 w-full items-center gap-3 rounded-control px-4 text-left font-semibold text-fg-secondary hover:bg-overlay-hover aria-pressed:bg-overlay-selected aria-pressed:text-fg-primary";
  const songs = playable(data.files).length;
  return (
    <>
      <p className="max-w-2xl text-fg-secondary">{t("local.about")}</p>
      {data.folders.length > 0 && <Folders data={data} />}
      {songs === 0 ? (
        <Empty text={t("local.empty")} icon={FolderIcon} />
      ) : (
        <div className="grid gap-x-10 gap-y-6 min-[1200px]:grid-cols-[240px_minmax(0,1fr)]">
          <div role="group" aria-label={t("tab.folders")} className="-mx-4 max-h-[60vh] overflow-y-auto max-[1199px]:max-h-44">
            <button type="button" aria-pressed={!dir} className={place} onClick={() => go({ dir: "" })}>
              <span className="min-w-0 flex-1 truncate">{t("local.everything")}</span>
              <span className={mono}>{songs}</span>
            </button>
            {dirs.map(([name, inside]) => (
              <button key={name} type="button" aria-pressed={dir?.[0] === name} className={place} onClick={() => go({ dir: name })}>
                <FolderIcon aria-hidden className="size-4 shrink-0" />
                <span className="min-w-0 flex-1 truncate" title={name}>
                  {name}
                </span>
                <span className={mono}>{inside.length}</span>
              </button>
            ))}
          </div>
          <div className="flex min-w-0 flex-col gap-6">
            <div className="flex flex-wrap items-center gap-2">
              {(["files", "albums", "artists"] as const).map((name) => (
                <button key={name} type="button" aria-pressed={view === name} className={chip} onClick={() => go({ view: name })}>
                  {t(`tab.${name === "files" ? "songs" : name}`)}
                </button>
              ))}
              <SearchField className="ml-auto w-64" aria-label={t("local.filter")} placeholder={t("local.filter")} value={filter} onChange={(e) => setFilter(e.target.value)} />
            </div>
            <View files={files} />
          </div>
        </div>
      )}
    </>
  );
}

/** An album made of files on this computer. */
export function LocalAlbum() {
  const { t } = useTranslation();
  const id = useParams().browseId!;
  const { data, error, refetch } = useLocal();
  if (error) return <ErrorState error={toApiError(error)} retry={() => void refetch()} />;
  if (!data) return <Skeleton />;
  const files = playable(data.files).filter((f) => f.track.album?.browseId === id);
  const [album] = localAlbums(files);
  if (!album) return <Empty text={t("local.empty")} />;
  const tracks = tracksOf(inAlbumOrder(files));
  return (
    <>
      <CollectionHeader
        kind="album"
        title={album.title}
        cover={album.thumbnailUrl}
        over={[t("kind.album"), album.year].filter(Boolean).join(" · ")}
        meta={
          <>
            <span className="font-semibold text-fg-primary">{album.artists.join(", ")}</span>
            <span className={`ml-4 ${caps}`}>{lengthOf(tracks, t)}</span>
          </>
        }
      >
        <PlayButtons tracks={tracks} />
        <ExportMenu icon="ring" name={album.title} tracks={tracks} />
      </CollectionHeader>
      <TrackList tracks={tracks} album={album.artists} />
    </>
  );
}
