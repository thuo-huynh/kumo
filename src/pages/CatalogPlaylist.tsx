import { useTranslation } from "react-i18next";
import { useParams } from "react-router";
import { api } from "../lib/api";
import { catalogKeys, useCatalog } from "../lib/queries";
import { KeepButton } from "../components/Downloads";
import { PinButton } from "../components/PinButton";
import { CollectionHeader } from "../components/CollectionHeader";
import { ErrorState, Skeleton, StaleNotice } from "../components/PageState";
import { ExportMenu } from "../components/ExportMenu";
import { PlayButtons, TrackList } from "../components/TrackList";
import { caps } from "../components/ui";
import { lengthOf } from "../lib/length";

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
          over={[t("kind.playlist"), data.playlist.author].filter(Boolean).join(" · ")}
          meta={<span className={caps}>{lengthOf(data.tracks, t)}</span>}
        >
          <PlayButtons tracks={data.tracks} />
          <KeepButton owner={`catalog:${id}`} name={data.playlist.title} tracks={data.tracks} />
          <PinButton item={{ type: "playlist", ...data.playlist }} />
          <ExportMenu icon="ring" name={data.playlist.title} tracks={data.tracks} />
        </CollectionHeader>
      )}
      {loading && <Skeleton />}
      {error && <ErrorState error={error} retry={retry} />}
      {data && <TrackList tracks={data.tracks} />}
    </>
  );
}
