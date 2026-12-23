import { DropdownMenu, Tabs } from "radix-ui";
import { useState } from "react";
import { useTranslation } from "react-i18next";
import { Link, useSearchParams } from "react-router";
import { api, type CatalogItem, type Playlist } from "../lib/api";
import { useFollowedArtists, useLibraryMutation, usePlaylists, useSavedAlbums } from "../lib/queries";
import { Grid } from "../components/Card";
import { Cover } from "../components/Cover";
import { updateSettings, useSettings } from "../stores/settings";
import { DownloadsTab } from "../components/Downloads";
import { DeleteDialog, NameDialog } from "../components/dialogs";
import { Upcoming } from "../components/Upcoming";
import { RulePlaylists } from "../components/RuleEditor";
import { Empty } from "../components/PageState";
import { menuContent, menuItem, PageTitle, primaryButton, secondaryButton, Tip } from "../components/ui";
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
      <div className="my-4 flex flex-wrap gap-2">
        <button type="button" className={primaryButton} onClick={() => setCreating(true)}>
          {t("library.newPlaylist")}
        </button>
        <Link to="/library/import" className={secondaryButton}>
          {t("import.open")}
        </Link>
      </div>
      <ul>
        {playlists.map((p) => (
          <li key={p.id} className="flex h-14 items-center gap-3 rounded-control px-2 hover:bg-overlay-hover">
            <Link
              to={p.isLiked ? "/liked" : `/library/playlist/${p.id}`}
              className="flex min-w-0 flex-1 items-center gap-3"
            >
              {p.thumbnailUrl && !p.isLiked ? (
                <Cover url={p.thumbnailUrl} size={40} alt="" kind="playlist" />
              ) : (
                <span className="flex size-10 items-center justify-center rounded-surface bg-bg-overlay text-accent">
                  {p.isLiked ? <HeartIcon className="size-4" /> : <PlaylistIcon className="size-4" />}
                </span>
              )}
              <span className="min-w-0">
                <span className="block truncate font-semibold">{p.isLiked ? t("library.liked") : p.name}</span>
                <span className="block text-[13px] text-fg-secondary">{t("track.count", { count: p.trackCount })}</span>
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

/** Saved albums or Followed artists: filtered, sorted, as a grid or a list. */
function Saved<T extends CatalogItem>({
  items,
  name,
  creator,
  to,
}: {
  items: T[];
  name: (item: T) => string;
  creator: (item: T) => string;
  to: (item: T) => string;
}) {
  const { t } = useTranslation();
  const view = useSettings((s) => s.libraryView) || "list";
  const sort = useSettings((s) => s.librarySort) || "added";
  const [filter, setFilter] = useState("");
  const wanted = filter.trim().toLocaleLowerCase();
  // The Library returns the newest first, which is the "added" order.
  const shown = items.filter((i) => `${name(i)} ${creator(i)}`.toLocaleLowerCase().includes(wanted));
  if (sort === "name") shown.sort((a, b) => name(a).localeCompare(name(b)));
  if (sort === "creator") shown.sort((a, b) => creator(a).localeCompare(creator(b)));
  const control = "h-9 rounded-control border border-hairline-control bg-bg-base px-3 text-[13px]";
  return (
    <>
      <div className="mt-4 flex flex-wrap gap-2">
        <input
          type="search"
          aria-label={t("library.filter")}
          placeholder={t("library.filter")}
          className={control}
          value={filter}
          onChange={(e) => setFilter(e.target.value)}
        />
        <select
          aria-label={t("library.sort")}
          className={control}
          value={sort}
          onChange={(e) => void updateSettings({ librarySort: e.target.value })}
        >
          <option value="added">{t("library.sortAdded")}</option>
          <option value="name">{t("library.sortName")}</option>
          <option value="creator">{t("library.sortCreator")}</option>
        </select>
        <button
          type="button"
          className={secondaryButton}
          onClick={() => void updateSettings({ libraryView: view === "grid" ? "list" : "grid" })}
        >
          {t(view === "grid" ? "library.asList" : "library.asGrid")}
        </button>
      </div>
      {view === "grid" ? (
        <Grid items={shown} />
      ) : (
        <ul className="mt-4">
          {shown.map((item) => (
            <li key={to(item)}>
              <Link to={to(item)} className="flex h-14 items-center gap-3 rounded-control px-2 hover:bg-overlay-hover">
                <Cover url={item.thumbnailUrl} size={40} alt="" kind={item.type === "artist" ? "artist" : "album"} />
                <span className="min-w-0">
                  <span className="block truncate font-semibold">{name(item)}</span>
                  <span className="block truncate text-[13px] text-fg-secondary">{creator(item)}</span>
                </span>
              </Link>
            </li>
          ))}
        </ul>
      )}
    </>
  );
}

function Albums() {
  const { t } = useTranslation();
  const albums = useSavedAlbums().data ?? [];
  if (!albums.length) return <Empty text={t("library.emptyAlbums")} />;
  return (
    <Saved
      items={albums.map((a) => ({ type: "album" as const, ...a }))}
      name={(a) => a.title}
      creator={(a) => a.artists.join(", ")}
      to={(a) => `/album/${a.browseId}`}
    />
  );
}

function Artists() {
  const { t } = useTranslation();
  const artists = useFollowedArtists().data ?? [];
  if (!artists.length) return <Empty text={t("library.emptyArtists")} />;
  return (
    <>
      <Saved
        items={artists.map((a) => ({ type: "artist" as const, ...a }))}
        name={(a) => a.name}
        creator={(a) => a.name}
        to={(a) => `/artist/${a.channelId}`}
      />
      <Upcoming artists={artists} />
    </>
  );
}

const TABS = { playlists: Playlists, albums: Albums, artists: Artists, rules: RulePlaylists, downloads: DownloadsTab };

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
