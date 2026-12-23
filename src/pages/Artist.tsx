import { useQuery } from "@tanstack/react-query";
import { useState } from "react";
import { useTranslation } from "react-i18next";
import { useParams } from "react-router";
import { api, type AlbumSummary, type More } from "../lib/api";
import { catalogKeys, useCatalog, useFollowedArtists, useToggleFollowed } from "../lib/queries";
import { Grid } from "../components/Card";
import { isSpotify } from "../lib/origin";
import { Matched } from "../components/Matched";
import { PinButton } from "../components/PinButton";
import { CollectionHeader } from "../components/CollectionHeader";
import { ErrorState, Skeleton, StaleNotice } from "../components/PageState";
import { PlayButtons, TrackList } from "../components/TrackList";
import { RadioButton } from "../components/RadioButton";
import { secondaryButton } from "../components/ui";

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
    <section className="mt-8">
      <h2 className="font-display text-[22px] font-bold">{title}</h2>
      <Grid items={(all.data?.length ? all.data : albums).map((a) => ({ type: "album", ...a }))} />
      {more && !all.data && (
        <button
          type="button"
          className={`mt-3 ${secondaryButton}`}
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
  return (
    <>
      {stale && <StaleNotice />}
      {artist && (
        <CollectionHeader kind="artist" title={artist.name} cover={artist.thumbnailUrl} meta={t("kind.artist")}>
          <PlayButtons tracks={data?.topSongs ?? []} />
          <RadioButton seed={{ kind: "artist", channelId: id }} />
          <PinButton item={{ type: "artist", ...artist }} />
          <button
            type="button"
            className={secondaryButton}
            aria-pressed={!!followed}
            onClick={() => toggle.mutate(artist)}
          >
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
      {data && <Releases title={t("artist.albums")} albums={data.albums} more={data.moreAlbums} />}
      {data && <Releases title={t("artist.singles")} albums={data.singles} more={data.moreSingles} />}
    </>
  );
}
