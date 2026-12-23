import { useState } from "react";
import { useTranslation } from "react-i18next";
import UpIcon from "../assets/icons/chevron-up.svg?react";
import DownIcon from "../assets/icons/chevron-down.svg?react";
import { api, type HomeShelf } from "../lib/api";
import { arrange, moveShelf, toggleHidden, useHomeLayout } from "../lib/home";
import { catalogKeys, useCatalog, useFollowedArtists, usePlaylists, useSavedAlbums } from "../lib/queries";
import { Shelf } from "../components/Card";
import { Empty, ErrorState, Skeleton, StaleNotice } from "../components/PageState";
import { IconButton, PageTitle, secondaryButton } from "../components/ui";

/** More are in the Library. */
const MOST = 30;

/** What the Library holds: playlists, Saved albums and Followed artists. */
function useOwnShelves(): HomeShelf[] {
  const { t } = useTranslation();
  const playlists = (usePlaylists().data ?? []).filter((p) => p.trackCount > 0);
  const albums = useSavedAlbums().data ?? [];
  const artists = useFollowedArtists().data ?? [];
  const shelves: HomeShelf[] = [
    { title: t("home.playlists"), items: playlists.map((p) => ({ type: "library", ...p })) },
    { title: t("home.albums"), items: albums.map((a) => ({ type: "album", ...a })) },
    { title: t("home.artists"), items: artists.map((a) => ({ type: "artist", ...a })) },
  ];
  return shelves.filter((s) => s.items.length).map((s) => ({ ...s, items: s.items.slice(0, MOST) }));
}

export default function Home() {
  const { t } = useTranslation();
  const { data, loading, error, stale, retry } = useCatalog(catalogKeys.home, api.home);
  const { hidden, order, pins } = useHomeLayout();
  const [editing, setEditing] = useState(false);
  const own = useOwnShelves();
  const shelves = arrange([...own, ...(data ?? [])], order);
  const titles = shelves.map((s) => s.title);
  return (
    <>
      <div className="flex items-center justify-between gap-3">
        <PageTitle>{t("home.title")}</PageTitle>
        {shelves.length > 0 && (
          <button type="button" className={secondaryButton} aria-pressed={editing} onClick={() => setEditing(!editing)}>
            {t(editing ? "home.done" : "home.customize")}
          </button>
        )}
      </div>
      {stale && <StaleNotice />}
      {data?.length === 0 && !own.length && <Empty text={t("home.empty")} />}
      {pins.length > 0 && <Shelf title={t("home.pinned")} items={pins} />}
      {editing ? (
        <ul className="mt-6 max-w-xl">
          {shelves.map((shelf, i) => (
            <li key={shelf.title} className="flex h-11 items-center gap-2">
              <label className="flex min-w-0 flex-1 items-center gap-2">
                <input
                  type="checkbox"
                  className="accent-(--k-accent-base)"
                  checked={!hidden.includes(shelf.title)}
                  onChange={() => void toggleHidden(shelf.title)}
                />
                <span className="truncate">{shelf.title}</span>
              </label>
              <IconButton label={t("track.moveUp")} disabled={i === 0} onClick={() => void moveShelf(titles, i, i - 1)}>
                <UpIcon className="size-4" />
              </IconButton>
              <IconButton
                label={t("track.moveDown")}
                disabled={i === shelves.length - 1}
                onClick={() => void moveShelf(titles, i, i + 1)}
              >
                <DownIcon className="size-4" />
              </IconButton>
            </li>
          ))}
        </ul>
      ) : (
        shelves
          .filter((s) => !hidden.includes(s.title))
          .map((s, i) => <Shelf key={i} title={s.title} items={s.items} />)
      )}
      {loading && <Skeleton />}
      {error && <ErrorState error={error} retry={retry} />}
    </>
  );
}
