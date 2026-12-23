import { useTranslation } from "react-i18next";
import { Link, useParams } from "react-router";
import CheckIcon from "../assets/icons/check.svg?react";
import PlusIcon from "../assets/icons/plus.svg?react";
import { api } from "../lib/api";
import { lengthOf } from "../lib/length";
import { catalogKeys, useCatalog, useSavedAlbums, useToggleSavedAlbum } from "../lib/queries";
import { ExportMenu } from "../components/ExportMenu";
import { KeepButton } from "../components/Downloads";
import { Matched } from "../components/Matched";
import { PinButton } from "../components/PinButton";
import { CollectionHeader } from "../components/CollectionHeader";
import { ErrorState, Skeleton, StaleNotice } from "../components/PageState";
import { PlayButtons, TrackList } from "../components/TrackList";
import { RadioButton } from "../components/RadioButton";
import { Shelf } from "../components/Card";
import { caps, moreLink, secondaryButton } from "../components/ui";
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

/** The artist's other releases, once their page has been fetched. */
function Others({ artistId, name, not }: { artistId: string; name: string; not: string }) {
  const { t } = useTranslation();
  const { data } = useCatalog(catalogKeys.artist(artistId), () => api.artist(artistId));
  const others = [...(data?.albums ?? []), ...(data?.singles ?? [])].filter((a) => a.browseId !== not).slice(0, 12);
  if (!others.length) return null;
  return (
    <Shelf
      title={t("collection.more", { name })}
      items={others.map((a) => ({ type: "album", ...a }))}
      more={
        <Link to={`/artist/${artistId}`} className={moreLink}>
          {t("collection.all")}
        </Link>
      }
    />
  );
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
  const by = album?.artists.join(", ") ?? "";
  const artistId = tracks.find((x) => x.artistId && x.artists[0] === album?.artists[0])?.artistId;
  return (
    <>
      {stale && <StaleNotice />}
      {album && (
        <CollectionHeader
          kind="album"
          title={album.title}
          cover={album.thumbnailUrl}
          over={[t(`kind.${album.kind}`), album.year].filter(Boolean).join(" · ")}
          meta={
            <>
              {artistId ? (
                <Link to={`/artist/${artistId}`} className="font-semibold text-fg-primary hover:underline">
                  {by}
                </Link>
              ) : (
                <span className="font-semibold text-fg-primary">{by}</span>
              )}
              {data && <span className={`ml-4 ${caps}`}>{lengthOf(tracks, t)}</span>}
            </>
          }
        >
          <PlayButtons tracks={tracks} />
          <button type="button" className={secondaryButton} aria-pressed={!!saved} onClick={() => toggle.mutate(album)}>
            {saved ? <CheckIcon aria-hidden className="size-[18px]" /> : <PlusIcon aria-hidden className="size-[18px]" />}
            {t(saved ? "library.savedAlbum" : "library.save")}
          </button>
          <KeepButton owner={`album:${id}`} name={album.title} tracks={tracks} />
          <RadioButton seed={{ kind: "album", browseId: id }} />
          <PinButton item={{ type: "album", ...album }} />
          <ExportMenu icon="ring" name={album.title} tracks={tracks} />
        </CollectionHeader>
      )}
      {loading && <Skeleton />}
      {error && <ErrorState error={error} retry={retry} />}
      <TrackList tracks={tracks} album={album?.artists ?? []} />
      {artistId && <Others key={artistId} artistId={artistId} name={album!.artists[0]} not={id} />}
    </>
  );
}
