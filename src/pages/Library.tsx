import { DropdownMenu, Tabs } from "radix-ui";
import { useState } from "react";
import { useTranslation } from "react-i18next";
import { Link, useSearchParams } from "react-router";
import { api, type Playlist } from "../lib/api";
import { useFollowedArtists, useLibraryMutation, usePlaylists, useSavedAlbums } from "../lib/queries";
import { Grid } from "../components/Card";
import { DeleteDialog, NameDialog } from "../components/dialogs";
import { Empty } from "../components/PageState";
import { menuContent, menuItem, PageTitle, primaryButton, Tip } from "../components/ui";
import MoreIcon from "../assets/icons/more.svg?react";
import HeartIcon from "../assets/icons/heart-filled.svg?react";
import PlaylistIcon from "../assets/icons/playlist.svg?react";

function Playlists() {
  const { t } = useTranslation();
  const playlists = usePlaylists().data ?? [];
  const [creating, setCreating] = useState(false);
  const [renaming, setRenaming] = useState<Playlist | null>(null);
  const [deleting, setDeleting] = useState<Playlist | null>(null);
  const create = useLibraryMutation(api.createPlaylist);
  const rename = useLibraryMutation((p: { id: string; name: string }) => api.renamePlaylist(p.id, p.name));
  const remove = useLibraryMutation(api.deletePlaylist);
  return (
    <>
      <button type="button" className={`${primaryButton} my-4`} onClick={() => setCreating(true)}>
        {t("library.newPlaylist")}
      </button>
      <ul>
        {playlists.map((p) => (
          <li key={p.id} className="flex h-14 items-center gap-3 rounded-control px-2 hover:bg-overlay-hover">
            <Link to={p.isLiked ? "/liked" : `/library/playlist/${p.id}`} className="flex min-w-0 flex-1 items-center gap-3">
              <span className="flex size-10 items-center justify-center rounded-surface bg-bg-overlay text-accent">
                {p.isLiked ? <HeartIcon className="size-4" /> : <PlaylistIcon className="size-4" />}
              </span>
              <span className="min-w-0">
                <span className="block truncate font-semibold">{p.isLiked ? t("library.liked") : p.name}</span>
                <span className="block text-[13px] text-fg-tertiary">{t("track.count", { count: p.trackCount })}</span>
              </span>
            </Link>
            {!p.isLiked && (
              <DropdownMenu.Root>
                <Tip label={t("library.actions", { name: p.name })}>
                  <DropdownMenu.Trigger
                    aria-label={t("library.actions", { name: p.name })}
                    className="flex size-8 items-center justify-center rounded-control text-fg-secondary"
                  >
                    <MoreIcon className="size-4" />
                  </DropdownMenu.Trigger>
                </Tip>
                <DropdownMenu.Portal>
                  <DropdownMenu.Content align="end" className={menuContent}>
                    <DropdownMenu.Item className={menuItem} onSelect={() => setRenaming(p)}>
                      {t("library.rename")}
                    </DropdownMenu.Item>
                    <DropdownMenu.Item className={menuItem} onSelect={() => setDeleting(p)}>
                      {t("library.delete")}
                    </DropdownMenu.Item>
                  </DropdownMenu.Content>
                </DropdownMenu.Portal>
              </DropdownMenu.Root>
            )}
          </li>
        ))}
      </ul>
      <NameDialog
        open={creating}
        onClose={() => setCreating(false)}
        title={t("library.newPlaylist")}
        submitLabel={t("library.create")}
        onSubmit={(name) => create.mutate(name)}
      />
      <NameDialog
        key={renaming?.id}
        open={!!renaming}
        onClose={() => setRenaming(null)}
        title={t("library.rename")}
        initial={renaming?.name}
        submitLabel={t("library.rename")}
        onSubmit={(name) => renaming && rename.mutate({ id: renaming.id, name })}
      />
      <DeleteDialog playlist={deleting} onClose={() => setDeleting(null)} onConfirm={(id) => remove.mutate(id)} />
    </>
  );
}

function Albums() {
  const { t } = useTranslation();
  const albums = useSavedAlbums().data ?? [];
  if (!albums.length) return <Empty text={t("library.emptyAlbums")} />;
  return <Grid items={albums.map((a) => ({ type: "album", ...a }))} />;
}

function Artists() {
  const { t } = useTranslation();
  const artists = useFollowedArtists().data ?? [];
  if (!artists.length) return <Empty text={t("library.emptyArtists")} />;
  return <Grid items={artists.map((a) => ({ type: "artist", ...a }))} />;
}

const TABS = { playlists: Playlists, albums: Albums, artists: Artists };

export default function Library() {
  const { t } = useTranslation();
  const [params, setParams] = useSearchParams();
  const tab = params.get("tab") ?? "playlists";
  return (
    <>
      <PageTitle>{t("library.title")}</PageTitle>
      <Tabs.Root value={tab} onValueChange={(value) => setParams({ tab: value }, { replace: true })}>
        <Tabs.List className="mt-4 flex gap-1">
          {Object.keys(TABS).map((value) => (
            <Tabs.Trigger
              key={value}
              value={value}
              className="h-8 rounded-control px-3 text-[13px] text-fg-secondary data-[state=active]:bg-overlay-selected data-[state=active]:text-fg-primary"
            >
              {t(`tab.${value}`)}
            </Tabs.Trigger>
          ))}
        </Tabs.List>
        {Object.entries(TABS).map(([value, Content]) => (
          <Tabs.Content key={value} value={value}>
            <Content />
          </Tabs.Content>
        ))}
      </Tabs.Root>
    </>
  );
}
