import { useTranslation } from "react-i18next";
import { useParams } from "react-router";
import { api } from "../lib/api";
import { catalogKeys, useCatalog, useSavedAlbums, useToggleSavedAlbum } from "../lib/queries";
import { ExportMenu } from "../components/ExportMenu";
import { KeepButton } from "../components/Downloads";
import { Matched } from "../components/Matched";
import { PinButton } from "../components/PinButton";
import { CollectionHeader } from "../components/CollectionHeader";
import { ErrorState, Skeleton, StaleNotice } from "../components/PageState";
import { PlayButtons, TrackList } from "../components/TrackList";
import { RadioButton } from "../components/RadioButton";
import { secondaryButton } from "../components/ui";
import { isSpotify, isYoutube } from "../lib/origin";
import { isSpoken } from "../lib/shows";
import { LocalAlbum } from "./Local";
import Show from "./Show";

export default function Album() {
  const id = useParams().browseId!;
  if (isSpoken(id)) return <Show />;
  if (isSpotify(id)) return <Matched id={id} to="album" />;
  return isYoutube(id) ? <CatalogAlbum /> : <LocalAlbum />;
}

function CatalogAlbum() {
  const { t } = useTranslation();
  const id = useParams().browseId!;
  const { data, loading, error, stale, retry } = useCatalog(catalogKeys.album(id), () => api.album(id));
  const saved = useSavedAlbums().data?.find((a) => a.browseId === id);
  const toggle = useToggleSavedAlbum();
  // Offline, a Saved album still has its header.
  const album = data?.album ?? saved;
  const tracks = data?.tracks ?? [];
  return (
    <>
      {stale && <StaleNotice />}
      {album && (
        <CollectionHeader
          kind="album"
          title={album.title}
          cover={album.thumbnailUrl}
          meta={[t(`kind.${album.kind}`), album.artists.join(", "), album.year, data && t("track.count", { count: tracks.length })]
            .filter(Boolean)
            .join(" · ")}
        >
          <PlayButtons tracks={tracks} />
          <RadioButton seed={{ kind: "album", browseId: id }} />
          <PinButton item={{ type: "album", ...album }} />
          <KeepButton owner={`album:${id}`} name={album.title} tracks={tracks} />
          <ExportMenu name={album.title} tracks={tracks} />
          <button type="button" className={secondaryButton} aria-pressed={!!saved} onClick={() => toggle.mutate(album)}>
            {t(saved ? "library.unsave" : "library.save")}
          </button>
        </CollectionHeader>
      )}
      {loading && <Skeleton />}
      {error && <ErrorState error={error} retry={retry} />}
      <TrackList tracks={tracks} />
    </>
  );
}
