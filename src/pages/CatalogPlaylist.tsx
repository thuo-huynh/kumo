import { useQuery } from "@tanstack/react-query";
import { useTranslation } from "react-i18next";
import { Link, Navigate, useParams } from "react-router";
import PlusIcon from "../assets/icons/plus.svg?react";
import { api } from "../lib/api";
import { dataApi } from "../lib/data";
import { isSpotify } from "../lib/origin";
import { openPlaylist } from "../lib/playItem";
import { catalogKeys, useCatalog, useLibraryMutation } from "../lib/queries";
import { KeepButton } from "../components/Downloads";
import { PinButton } from "../components/PinButton";
import { CollectionHeader } from "../components/CollectionHeader";
import { ErrorState, Skeleton, StaleNotice } from "../components/PageState";
import { ExportMenu } from "../components/ExportMenu";
import { PlayButtons, TrackList } from "../components/TrackList";
import { caps, secondaryButton, smallButton } from "../components/ui";
import { lengthOf } from "../lib/length";
import { toast } from "../stores/ui";

export default function CatalogPlaylist() {
  const id = useParams().playlistId!;
  return <Playlist key={id} id={id} />;
}

/** A playlist of the Catalog, or one of Spotify that is not in the Library. Neither can be changed. */
function Playlist({ id }: { id: string }) {
  const { t } = useTranslation();
  const ofSpotify = isSpotify(id);
  const { data, loading, error, stale, retry } = useCatalog(catalogKeys.playlist(id), () => openPlaylist(id));
  const waiting = (data?.tracks ?? []).map((x) => x.videoId).filter(isSpotify);
  // Songs already found go by the id they play with. Under "library", as each one found changes that.
  const found = useQuery({
    queryKey: ["library", "spotify", id, waiting],
    queryFn: () => api.spotifyFound(waiting).then((songs) => songs ?? {}),
    enabled: waiting.length > 0,
    placeholderData: (before) => before,
  }).data;
  const save = useLibraryMutation(
    (name: string) => dataApi.saveSmartList(name, data!.tracks),
    (_, name) => toast(t("smartLists.saved", { name })),
  );
  if (data?.libraryId) return <Navigate replace to={`/library/playlist/${data.libraryId}`} />;
  const tracks = (data?.tracks ?? []).map((x) => found?.[x.videoId] ?? x);
  return (
    <>
      {stale && <StaleNotice />}
      {data && (
        <CollectionHeader
          kind="playlist"
          title={data.playlist.title}
          cover={data.playlist.thumbnailUrl}
          over={[...new Set([ofSpotify ? "Spotify" : t("kind.playlist"), data.playlist.author])].filter(Boolean).join(" · ")}
          meta={<span className={caps}>{lengthOf(tracks, t)}</span>}
        >
          <PlayButtons tracks={tracks} />
          {ofSpotify ? (
            <button
              type="button"
              className={secondaryButton}
              disabled={!tracks.length || save.isPending}
              onClick={() => save.mutate(data.playlist.title)}
            >
              <PlusIcon aria-hidden className="size-[18px]" />
              {t("homeSource.save")}
            </button>
          ) : (
            <KeepButton owner={`catalog:${id}`} name={data.playlist.title} tracks={tracks} />
          )}
          <PinButton item={{ type: "playlist", ...data.playlist }} />
          <ExportMenu icon="ring" name={data.playlist.title} tracks={tracks} />
        </CollectionHeader>
      )}
      {loading && <Skeleton />}
      {error && (
        <ErrorState error={error} retry={retry} text={ofSpotify && error.code === "not_found" ? t("homeSource.closed") : undefined}>
          {error.code === "signed_out" && (
            <Link to="/settings/accounts" className={smallButton}>
              {t("spotify.signIn")}
            </Link>
          )}
        </ErrorState>
      )}
      {data && <TrackList tracks={tracks} />}
    </>
  );
}
