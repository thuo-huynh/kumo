import { Tabs } from "radix-ui";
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
  type LocalFile,
} from "../lib/local";
import { useLibraryMutation } from "../lib/queries";
import { Grid } from "../components/Card";
import { CollectionHeader } from "../components/CollectionHeader";
import { ExportMenu } from "../components/ExportMenu";
import { Empty, ErrorState, Skeleton } from "../components/PageState";
import { PlayButtons, TrackList } from "../components/TrackList";
import { IconButton, PageTitle, primaryButton, secondaryButton } from "../components/ui";
import CloseIcon from "../assets/icons/close.svg?react";

const tracksOf = (files: LocalFile[]) => files.map((f) => f.track);

/** Names on the left lead to their Tracks: Artists, or folders. */
function Groups({ groups }: { groups: [string, LocalFile[]][] }) {
  const { t } = useTranslation();
  const [params, setParams] = useSearchParams();
  const wanted = params.get("name");
  const open = groups.find(([name]) => name === wanted);
  if (open) {
    const tracks = tracksOf(inAlbumOrder(open[1]));
    return (
      <>
        <h2 className="mt-5 mb-3 font-display text-[22px] font-bold">{open[0]}</h2>
        <PlayButtons tracks={tracks} />
        <div className="mt-3">
          <TrackList tracks={tracks} />
        </div>
      </>
    );
  }
  return (
    <ul className="mt-4">
      {groups.map(([name, files]) => (
        <li key={name}>
          <button
            type="button"
            className="flex h-12 w-full items-center gap-3 rounded-control px-2 text-left hover:bg-overlay-hover"
            onClick={() => setParams((p) => ({ ...Object.fromEntries(p), name }))}
          >
            <span className="min-w-0 flex-1 truncate font-semibold">{name}</span>
            <span className="text-[13px] text-fg-secondary">{t("track.count", { count: files.length })}</span>
          </button>
        </li>
      ))}
    </ul>
  );
}

const VIEWS = {
  albums: ({ files }: { files: LocalFile[] }) => (
    <Grid items={localAlbums(files).map((a) => ({ type: "album", ...a }))} />
  ),
  artists: ({ files }: { files: LocalFile[] }) => <Groups groups={localArtists(files)} />,
  folders: ({ files }: { files: LocalFile[] }) => <Groups groups={localDirs(files)} />,
  files: ({ files }: { files: LocalFile[] }) => {
    const tracks = tracksOf(playable(files)).sort((a, b) => a.title.localeCompare(b.title));
    return (
      <div className="mt-4">
        <PlayButtons tracks={tracks} />
        <div className="mt-3">
          <TrackList tracks={tracks} />
        </div>
      </div>
    );
  },
};

export default function Local() {
  const { t } = useTranslation();
  const [params, setParams] = useSearchParams();
  const tab = params.get("tab") ?? "albums";
  const { data, error, refetch } = useLocal();
  const [busy, setBusy] = useState(false);
  const add = useLibraryMutation(localApi.addFolder);
  const remove = useLibraryMutation(localApi.removeFolder);
  const rescan = useLibraryMutation(localApi.rescan);
  const run = (action: () => Promise<unknown>) => {
    setBusy(true);
    void action()
      .catch(() => {})
      .finally(() => setBusy(false));
  };
  if (error) return <ErrorState error={toApiError(error)} retry={() => void refetch()} />;
  if (!data) return <Skeleton />;
  const broken = data.files.filter((f) => f.error);
  return (
    <>
      <PageTitle>{t("local.title")}</PageTitle>
      <p className="mt-1 max-w-xl text-[13px] text-fg-secondary">{t("local.about")}</p>
      <div className="my-4 flex flex-wrap items-center gap-2">
        <button
          type="button"
          className={primaryButton}
          disabled={busy}
          onClick={() => run(() => add.mutateAsync(undefined))}
        >
          {t("local.add")}
        </button>
        {data.folders.length > 0 && (
          <button
            type="button"
            className={secondaryButton}
            disabled={busy}
            onClick={() => run(() => rescan.mutateAsync(undefined))}
          >
            {t(busy ? "local.scanning" : "local.rescan")}
          </button>
        )}
      </div>
      <ul aria-label={t("local.folders")}>
        {data.folders.map((folder) => (
          <li key={folder.path} className="flex items-center gap-2 text-[13px] text-fg-secondary">
            <span className="truncate font-mono">{folder.path}</span>
            {folder.missing && <span className="text-status-error">{t("local.missing")}</span>}
            <IconButton
              label={t("local.removeFolder", { path: folder.path })}
              onClick={() => remove.mutate(folder.path)}
            >
              <CloseIcon className="size-4" />
            </IconButton>
          </li>
        ))}
      </ul>
      {broken.length > 0 && (
        <details className="mt-2 text-[13px]">
          <summary className="text-status-error">{t("local.broken", { count: broken.length })}</summary>
          <ul className="mt-1 max-h-48 overflow-y-auto text-fg-secondary select-text">
            {broken.map((f) => (
              <li key={f.path}>
                <span className="font-mono">{f.path}</span> {f.error}
              </li>
            ))}
          </ul>
        </details>
      )}
      {playable(data.files).length === 0 ? (
        <Empty text={t("local.empty")} />
      ) : (
        <Tabs.Root value={tab} onValueChange={(value) => setParams({ tab: value }, { replace: true })}>
          <Tabs.List className="mt-4 flex gap-1">
            {Object.keys(VIEWS).map((value) => (
              <Tabs.Trigger
                key={value}
                value={value}
                className="h-8 rounded-control px-3 text-[13px] text-fg-secondary data-[state=active]:bg-overlay-selected data-[state=active]:text-fg-primary"
                // The tab that is open leads back from one Artist or folder to all of them.
                onClick={() => value === tab && setParams({ tab: value })}
              >
                {t(`tab.${value}`)}
              </Tabs.Trigger>
            ))}
          </Tabs.List>
          {Object.entries(VIEWS).map(([value, View]) => (
            <Tabs.Content key={value} value={value}>
              <View files={data.files} />
            </Tabs.Content>
          ))}
        </Tabs.Root>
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
        meta={[album.artists.join(", "), album.year, t("track.count", { count: tracks.length })]
          .filter(Boolean)
          .join(" · ")}
      >
        <PlayButtons tracks={tracks} />
        <ExportMenu name={album.title} tracks={tracks} />
      </CollectionHeader>
      <TrackList tracks={tracks} />
    </>
  );
}
