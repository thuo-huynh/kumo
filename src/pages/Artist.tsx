import { useTranslation } from "react-i18next";
import { useParams } from "react-router";
import { api, type AlbumSummary } from "../lib/api";
import { catalogKeys, useCatalog, useFollowedArtists, useToggleFollowed } from "../lib/queries";
import { Grid } from "../components/Card";
import { PinButton } from "../components/PinButton";
import { CollectionHeader } from "../components/CollectionHeader";
import { ErrorState, Skeleton, StaleNotice } from "../components/PageState";
import { PlayButtons, TrackList } from "../components/TrackList";
import { secondaryButton } from "../components/ui";

function Releases({ title, albums }: { title: string; albums: AlbumSummary[] }) {
  if (!albums.length) return null;
  return (
    <section className="mt-8">
      <h2 className="font-display text-[22px] font-bold">{title}</h2>
      <Grid items={albums.map((a) => ({ type: "album", ...a }))} />
    </section>
  );
}

export default function Artist() {
  const { t } = useTranslation();
  const id = useParams().channelId!;
  const { data, loading, error, stale, retry } = useCatalog(catalogKeys.artist(id), () => api.artist(id));
  const followed = useFollowedArtists().data?.find((a) => a.channelId === id);
  const toggle = useToggleFollowed();
  const artist = data?.artist ?? followed;
  return (
    <>
      {stale && <StaleNotice />}
      {artist && (
        <CollectionHeader kind="artist" title={artist.name} cover={artist.thumbnailUrl} meta={t("kind.artist")}>
          <PlayButtons tracks={data?.topSongs ?? []} />
          <PinButton item={{ type: "artist", ...artist }} />
          <button type="button" className={secondaryButton} aria-pressed={!!followed} onClick={() => toggle.mutate(artist)}>
            {t(followed ? "library.unfollow" : "library.follow")}
          </button>
        </CollectionHeader>
      )}
      {loading && <Skeleton />}
      {error && <ErrorState error={error} retry={retry} />}
      {data && data.topSongs.length > 0 && (
        <section>
          <h2 className="mb-2 font-display text-[22px] font-bold">{t("artist.topSongs")}</h2>
          <TrackList tracks={data.topSongs} />
        </section>
      )}
      {data && <Releases title={t("artist.albums")} albums={data.albums} />}
      {data && <Releases title={t("artist.singles")} albums={data.singles} />}
    </>
  );
}
