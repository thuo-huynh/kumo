import { useState, type ReactNode } from "react";
import { useTranslation } from "react-i18next";
import { Link, Navigate, useParams, useSearchParams } from "react-router";
import DownloadIcon from "../assets/icons/download.svg?react";
import GridIcon from "../assets/icons/grid.svg?react";
import ListIcon from "../assets/icons/list.svg?react";
import PlusIcon from "../assets/icons/plus.svg?react";
import { cardGrid, Card } from "../components/Card";
import { Cover } from "../components/Cover";
import { NameDialog } from "../components/dialogs";
import { DownloadsTab, PauseDownloads } from "../components/Downloads";
import { Empty } from "../components/PageState";
import { PlaylistArt } from "../components/PlaylistArt";
import { PlaylistMenu } from "../components/PlaylistMenu";
import { RulePlaylists } from "../components/RuleEditor";
import { IconButton, LinkTabs, PageTitle, Pick, primaryButton, SearchField, secondaryButton } from "../components/ui";
import { Upcoming } from "../components/Upcoming";
import { api, type Playlist, type ShelfItem } from "../lib/api";
import { useFollowedArtists, useLibraryMutation, usePlaylists, useSavedAlbums } from "../lib/queries";
import { saveSettings } from "../lib/saveSettings";
import { useSettings } from "../stores/settings";
import { LocalActions, LocalTab } from "./Local";

interface Kept {
  item: ShelfItem;
  name: string;
  creator: string;
  to: string;
  /** Beside its name. */
  menu?: ReactNode;
}

/** Playlists, Saved albums or Followed artists: filtered, sorted, as a grid or a list. */
function Saved({ items, creators }: { items: Kept[]; /** Whether they are by somebody. */ creators?: boolean }) {
  const { t } = useTranslation();
  const view = useSettings((s) => s.libraryView) || "grid";
  const sort = useSettings((s) => s.librarySort) || "added";
  const [filter, setFilter] = useState("");
  const wanted = filter.trim().toLocaleLowerCase();
  // The Library returns the newest first, which is the "added" order.
  const shown = items.filter((i) => `${i.name} ${i.creator}`.toLocaleLowerCase().includes(wanted));
  if (sort === "name") shown.sort((a, b) => a.name.localeCompare(b.name));
  if (sort === "creator" && creators) shown.sort((a, b) => a.creator.localeCompare(b.creator));
  return (
    <>
      <div className="flex flex-wrap items-center gap-3">
        <SearchField className="mr-auto w-64" aria-label={t("library.filter")} placeholder={t("library.filter")} value={filter} onChange={(e) => setFilter(e.target.value)} />
        <Pick label={t("library.sort")} value={sort} onChange={(e) => saveSettings({ librarySort: e.target.value })}>
          <option value="added">{t("library.sortAdded")}</option>
          <option value="name">{t("library.sortName")}</option>
          {creators && <option value="creator">{t("library.sortCreator")}</option>}
        </Pick>
        <div className="flex rounded-control border border-hairline-control p-px">
          <IconButton label={t("library.asGrid")} active={view === "grid"} onClick={() => saveSettings({ libraryView: "grid" })}>
            <GridIcon className="size-[18px]" />
          </IconButton>
          <IconButton label={t("library.asList")} active={view === "list"} onClick={() => saveSettings({ libraryView: "list" })}>
            <ListIcon className="size-[18px]" />
          </IconButton>
        </div>
      </div>
      {view === "grid" ? (
        <div className={cardGrid}>
          {shown.map(({ item, to, menu }) => (
            <div key={to} className="relative min-w-0">
              <Card item={item} />
              {menu && <div className="absolute right-0 bottom-1">{menu}</div>}
            </div>
          ))}
        </div>
      ) : (
        <ul className="-mx-3">
          {shown.map(({ item, name, creator, to, menu }) => (
            <li key={to} className="flex h-16 items-center gap-2 rounded-surface px-3 hover:bg-overlay-hover">
              <Link to={to} className="flex min-w-0 flex-1 items-center gap-4">
                {item.type === "library" ? (
                  <PlaylistArt playlist={item} size={46} />
                ) : (
                  <Cover url={item.thumbnailUrl} size={46} alt="" kind={item.type === "artist" ? "artist" : "album"} />
                )}
                <span className="min-w-0">
                  <span className="block truncate text-[16px] leading-[1.35] font-semibold">{name}</span>
                  <span className="block truncate text-[14px] leading-[1.35] text-fg-secondary">{creator}</span>
                </span>
              </Link>
              {menu}
            </li>
          ))}
        </ul>
      )}
    </>
  );
}

function useNewPlaylist(): [dialog: ReactNode, open: () => void] {
  const { t } = useTranslation();
  const [creating, setCreating] = useState(false);
  const create = useLibraryMutation(api.createPlaylist);
  const dialog = (
    <NameDialog
      open={creating}
      onClose={() => setCreating(false)}
      title={t("library.newPlaylist")}
      submitLabel={t("library.create")}
      onSubmit={(name) => create.mutate(name)}
    />
  );
  return [dialog, () => setCreating(true)];
}

function NewPlaylist() {
  const { t } = useTranslation();
  const [dialog, open] = useNewPlaylist();
  return (
    <>
      <button type="button" className={primaryButton} onClick={open}>
        <PlusIcon aria-hidden className="size-[18px]" />
        {t("library.newPlaylist")}
      </button>
      {dialog}
    </>
  );
}

function Playlists() {
  const { t } = useTranslation();
  const kept = (p: Playlist): Kept => ({
    item: { type: "library", ...p },
    name: p.isLiked ? t("library.liked") : p.name,
    creator: t("track.count", { count: p.trackCount }),
    to: p.isLiked ? "/liked" : `/library/playlist/${p.id}`,
    menu: !p.isLiked && <PlaylistMenu playlist={p} className="size-9 text-fg-secondary hover:text-fg-primary" />,
  });
  return <Saved items={(usePlaylists().data ?? []).map(kept)} />;
}

function Albums() {
  const { t } = useTranslation();
  const albums = useSavedAlbums().data ?? [];
  if (!albums.length) return <Empty text={t("library.emptyAlbums")} />;
  return (
    <Saved
      creators
      items={albums.map((a) => ({ item: { type: "album", ...a }, name: a.title, creator: a.artists.join(", "), to: `/album/${a.browseId}` }))}
    />
  );
}

function Artists() {
  const { t } = useTranslation();
  const artists = useFollowedArtists().data ?? [];
  if (!artists.length) return <Empty text={t("library.emptyArtists")} />;
  return (
    <>
      <Saved items={artists.map((a) => ({ item: { type: "artist", ...a }, name: a.name, creator: t("kind.artist"), to: `/artist/${a.channelId}` }))} />
      <Upcoming artists={artists} />
    </>
  );
}

function Import() {
  const { t } = useTranslation();
  return (
    <Link to="/library/import" className={secondaryButton}>
      <DownloadIcon aria-hidden className="size-[18px]" />
      {t("import.open")}
    </Link>
  );
}

function NewRules() {
  const { t } = useTranslation();
  return (
    <Link to="/library/rules/new" className={primaryButton}>
      <PlusIcon aria-hidden className="size-[18px]" />
      {t("rules.new")}
    </Link>
  );
}

const TABS = {
  playlists: { Content: Playlists, actions: [Import, NewPlaylist] },
  albums: { Content: Albums, actions: [Import] },
  artists: { Content: Artists, actions: [Import] },
  rules: { Content: RulePlaylists, actions: [NewRules] },
  downloads: { Content: DownloadsTab, actions: [PauseDownloads] },
  local: { Content: LocalTab, actions: [LocalActions] },
};

const place = (tab: string) => (tab === "playlists" ? "/library" : `/library/${tab}`);

export default function Library() {
  const { t } = useTranslation();
  const tab = useParams().tab ?? "playlists";
  const [params] = useSearchParams();
  // Links from before the tabs were places of their own.
  const old = useParams().tab ? null : params.get("tab");
  if (old && old in TABS) return <Navigate replace to={place(old)} />;
  if (!(tab in TABS)) return <Navigate replace to="/library" />;
  const { Content, actions } = TABS[tab as keyof typeof TABS];
  return (
    <>
      <PageTitle
        actions={
          <div className="flex flex-wrap gap-2.5">
            {actions.map((Action, i) => (
              <Action key={i} />
            ))}
          </div>
        }
      >
        {t("library.title")}
      </PageTitle>
      <LinkTabs label={t("library.title")} tabs={Object.keys(TABS).map((name) => [place(name), t(name === "local" ? "local.title" : `tab.${name}`)] as const)} />
      <Content />
    </>
  );
}
