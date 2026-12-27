import { useQuery } from "@tanstack/react-query";
import { useState } from "react";
import { useTranslation } from "react-i18next";
import { useParams } from "react-router";
import CheckIcon from "../assets/icons/check.svg?react";
import PlusIcon from "../assets/icons/plus.svg?react";
import { api, type AlbumSummary, type More } from "../lib/api";
import { catalogKeys, useCatalog, useFollowedArtists, useToggleFollowed } from "../lib/queries";
import { Card, Grid, Shelf } from "../components/Card";
import { isSpotify } from "../lib/origin";
import { Matched } from "../components/Matched";
import { PinButton } from "../components/PinButton";
import { CollectionHeader } from "../components/CollectionHeader";
import { ErrorState, Skeleton, StaleNotice } from "../components/PageState";
import { PlayButtons, TrackList } from "../components/TrackList";
import { RadioButton } from "../components/RadioButton";
import { secondaryButton, SectionTitle } from "../components/ui";

function Releases({ title, albums, more }: { title: string; albums: AlbumSummary[]; more?: More }) {
  const { t } = useTranslation();
  const [wanted, setWanted] = useState(false);
  const all = useQuery({
    queryKey: ["catalog", "releases", more?.browseId, more?.params],
    queryFn: () => api.releases(more!),
    enabled: wanted && !!more,
  });
  if (!albums.length) return null;
  return (
    <section>
      <SectionTitle>{title}</SectionTitle>
      <Grid items={(all.data?.length ? all.data : albums).map((a) => ({ type: "album", ...a }))} />
      {more && !all.data && (
        <button
          type="button"
          className={`mt-5 ${secondaryButton}`}
          disabled={all.isFetching}
          onClick={() => (all.isError ? void all.refetch() : setWanted(true))}
        >
          {t(all.isError ? "state.retry" : "artist.showAll")}
        </button>
      )}
    </section>
  );
}

export default function Artist() {
  const id = useParams().channelId!;
  return isSpotify(id) ? <Matched id={id} to="artist" /> : <CatalogArtist />;
}

function CatalogArtist() {
  const { t } = useTranslation();
  const id = useParams().channelId!;
  const { data, loading, error, stale, retry } = useCatalog(catalogKeys.artist(id), () => api.artist(id));
  const followed = useFollowedArtists().data?.find((a) => a.channelId === id);
  const toggle = useToggleFollowed();
  const artist = data?.artist ?? followed;
  const songs = data?.topSongs ?? [];
  // An ordinary channel has these in place of songs. A saved copy may be older than both.
  const videos = data?.videos ?? [];
  const playlists = data?.playlists ?? [];
  const newest = [...(data?.albums ?? []), ...(data?.singles ?? [])].reduce<AlbumSummary | undefined>(
    (best, a) => (Number(a.year ?? 0) > Number(best?.year ?? 0) ? a : best),
    undefined,
  );
  return (
    <>
      {stale && <StaleNotice />}
      {artist && (
        <CollectionHeader kind="artist" title={artist.name} cover={artist.thumbnailUrl} over={t("kind.artist")}>
          <PlayButtons tracks={songs.length ? songs : videos} />
          <button
            type="button"
            className={secondaryButton}
            aria-pressed={!!followed}
            onClick={() => toggle.mutate(artist)}
          >
            {followed ? <CheckIcon aria-hidden className="size-[18px]" /> : <PlusIcon aria-hidden className="size-[18px]" />}
            {t(followed ? "library.following" : "library.follow")}
          </button>
          <RadioButton seed={{ kind: "artist", channelId: id }} />
          <PinButton item={{ type: "artist", ...artist }} />
        </CollectionHeader>
      )}
      {loading && <Skeleton />}
      {error && <ErrorState error={error} retry={retry} />}
      {data && data.topSongs.length > 0 && (
        <div className="grid gap-x-10 gap-y-9 min-[1200px]:grid-cols-[minmax(0,1fr)_minmax(220px,22vw)]">
          <section className="min-w-0">
            <SectionTitle>{t("artist.topSongs")}</SectionTitle>
            <TrackList tracks={data.topSongs} />
          </section>
          {newest && (
            <section className="hidden min-[1200px]:block">
              <SectionTitle>{t("collection.newest")}</SectionTitle>
              <Card item={{ type: "album", ...newest }} />
            </section>
          )}
        </div>
      )}
      {data && <Releases title={t("artist.albums")} albums={data.albums} more={data.moreAlbums} />}
      {data && <Releases title={t("artist.singles")} albums={data.singles} more={data.moreSingles} />}
      {videos.length > 0 && <Shelf title={t("artist.videos")} items={videos.map((v) => ({ type: "track", ...v }))} />}
      {playlists.length > 0 && <Shelf title={t("artist.playlists")} items={playlists.map((p) => ({ type: "playlist", ...p }))} />}
    </>
  );
}
