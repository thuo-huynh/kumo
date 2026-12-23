import { useTranslation } from "react-i18next";
import { useParams } from "react-router";
import { api } from "../lib/api";
import { catalogKeys, useCatalog } from "../lib/queries";
import { KeepButton } from "../components/Downloads";
import { PinButton } from "../components/PinButton";
import { CollectionHeader } from "../components/CollectionHeader";
import { ErrorState, Skeleton, StaleNotice } from "../components/PageState";
import { PlayButtons, TrackList } from "../components/TrackList";

export default function CatalogPlaylist() {
  const { t } = useTranslation();
  const id = useParams().playlistId!;
  const { data, loading, error, stale, retry } = useCatalog(catalogKeys.playlist(id), () => api.catalogPlaylist(id));
  return (
    <>
      {stale && <StaleNotice />}
      {data && (
        <CollectionHeader
          kind="playlist"
          title={data.playlist.title}
          cover={data.playlist.thumbnailUrl}
          meta={[data.playlist.author, t("track.count", { count: data.tracks.length })].filter(Boolean).join(" · ")}
        >
          <PlayButtons tracks={data.tracks} />
          <KeepButton owner={`catalog:${id}`} name={data.playlist.title} tracks={data.tracks} />
          <PinButton item={{ type: "playlist", ...data.playlist }} />
        </CollectionHeader>
      )}
      {loading && <Skeleton />}
      {error && <ErrorState error={error} retry={retry} />}
      {data && <TrackList tracks={data.tracks} />}
    </>
  );
}
