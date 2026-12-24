import { useTranslation } from "react-i18next";
import { useState } from "react";
import { useNavigate, useParams } from "react-router";
import SmartIcon from "../assets/icons/shuffle-smart.svg?react";
import { enhance, playNow, suggestionsWanted } from "../lib/queue";
import { radioApi } from "../lib/radio";
import { toast } from "../stores/ui";
import { api, toApiError, type Playlist, type Track } from "../lib/api";
import { lengthOf } from "../lib/length";
import { useRemoveFromPlaylist } from "../lib/libraryActions";
import { useLibraryMutation, useLiked, usePlaylist, useToggleLiked } from "../lib/queries";
import { Empty, ErrorState, Skeleton } from "../components/PageState";
import { KeepButton } from "../components/Downloads";
import { ExportMenu } from "../components/ExportMenu";
import { SmartReorder } from "../components/SmartReorder";
import { PlayButtons, TrackList } from "../components/TrackList";
import { CollectionHeader } from "../components/CollectionHeader";
import { ListTools, useArranged } from "../components/ListTools";
import { PlaylistArt } from "../components/PlaylistArt";
import { PlaylistMenu } from "../components/PlaylistMenu";
import { caps, secondaryButton } from "../components/ui";

/** Suggestions shown among a playlist's Tracks. The playlist itself is not changed. */
function useEnhanced(tracks: Track[]) {
  const { t } = useTranslation();
  const [suggestions, setSuggestions] = useState<Track[] | null>(null);
  const [busy, setBusy] = useState(false);
  const toggle = async () => {
    if (suggestions) return setSuggestions(null);
    setBusy(true);
    try {
      const found = await radioApi.suggestions(tracks, suggestionsWanted(playNow(tracks)));
      if (found.length) setSuggestions(found);
      else toast(t("radio.nothing"), "error");
    } catch (error) {
      toast(t(`error.${toApiError(error).code}`), "error");
    } finally {
      setBusy(false);
    }
  };
  let shown = tracks;
  if (suggestions && tracks.length) {
    const queue = enhance(playNow(tracks), suggestions);
    shown = queue.order.map((i) => queue.items[i]);
  }
  const dismiss = (track: Track) => setSuggestions((now) => now && now.filter((s) => s.videoId !== track.videoId));
  return { shown, on: suggestions !== null, busy, toggle, dismiss };
}

function EnhanceButton({ enhanced, empty }: { enhanced: ReturnType<typeof useEnhanced>; empty: boolean }) {
  const { t } = useTranslation();
  return (
    <button
      type="button"
      className={secondaryButton}
      aria-pressed={enhanced.on}
      disabled={empty || enhanced.busy}
      onClick={() => void enhanced.toggle()}
    >
      <SmartIcon className="size-[18px]" />
      {t("radio.enhance")}
    </button>
  );
}

/** What Liked Songs and the other Library playlists share. */
function Collection({
  playlist,
  tracks,
  remove,
  empty,
}: {
  playlist: Playlist;
  tracks: Track[];
  /** Left out where the heart does it. */
  remove?: (track: Track) => void;
  empty: string;
}) {
  const { t } = useTranslation();
  const navigate = useNavigate();
  const reorder = useLibraryMutation((ids: string[]) => api.reorderPlaylist(playlist.id, ids));
  const unlike = useToggleLiked();
  const enhanced = useEnhanced(tracks);
  const arranged = useArranged(enhanced.shown);
  const name = playlist.isLiked ? t("library.liked") : playlist.name;
  const owner = `playlist:${playlist.id}`;
  const listed = arranged.shown.length !== enhanced.shown.length || arranged.changed;
  return (
    <>
      <CollectionHeader
        kind="playlist"
        title={name}
        cover={playlist.isLiked ? undefined : (playlist.thumbnailUrl ?? undefined)}
        art={(size) => <PlaylistArt playlist={playlist} size={size} />}
        accented={playlist.isLiked}
        over={t(playlist.isLiked ? "kind.playlist" : "collection.yours")}
        meta={<span className={caps}>{lengthOf(tracks, t)}</span>}
      >
        <PlayButtons tracks={arranged.shown} />
        <EnhanceButton enhanced={enhanced} empty={!tracks.length} />
        <KeepButton owner={owner} name={name} tracks={tracks} />
        <SmartReorder icon="ring" list={owner} tracks={tracks} reorder={(ordered) => reorder.mutate(ordered.map((x) => x.videoId))} />
        <ExportMenu icon="ring" name={name} tracks={tracks} />
        {!playlist.isLiked && (
          <PlaylistMenu playlist={playlist} className="size-[42px] border border-hairline-control" deleted={() => void navigate("/library")} />
        )}
      </CollectionHeader>
      {tracks.length === 0 ? (
        <Empty text={empty} />
      ) : (
        <>
          <ListTools arranged={arranged} />
          {arranged.shown.length === 0 && <p className="text-fg-secondary">{t("list.nothing")}</p>}
          <TrackList
            tracks={arranged.shown}
            // Moving is for the playlist's own order, so not while suggestions are in it or it is shown in another.
            onMove={
              enhanced.on || listed || playlist.isLiked
                ? undefined
                : (from, to) => {
                    const ids = tracks.map((x) => x.videoId);
                    ids.splice(to, 0, ...ids.splice(from, 1));
                    reorder.mutate(ids);
                  }
            }
            onRemove={
              remove || enhanced.on ? (track) => (track.suggested ? enhanced.dismiss(track) : (remove ?? unlike.mutate)(track)) : undefined
            }
          />
        </>
      )}
    </>
  );
}

export function Liked() {
  const { t } = useTranslation();
  const { data, error, refetch } = useLiked();
  if (error) return <ErrorState error={toApiError(error)} retry={() => void refetch()} />;
  if (!data) return <Skeleton />;
  return (
    <Collection
      playlist={{ id: "liked", name: "", isLiked: true, trackCount: data.length }}
      tracks={data}
      empty={t("library.emptyLiked")}
    />
  );
}

export default function LibraryPlaylist() {
  const id = useParams().id!;
  return <Page key={id} id={id} />;
}

function Page({ id }: { id: string }) {
  const { t } = useTranslation();
  const { data, error, refetch } = usePlaylist(id);
  const remove = useRemoveFromPlaylist({ id, name: data?.playlist.name ?? "" });
  if (error) return <ErrorState error={toApiError(error)} retry={() => void refetch()} />;
  if (!data) return <Skeleton />;
  return (
    <Collection playlist={data.playlist} tracks={data.tracks} remove={(track) => remove.mutate(track)} empty={t("library.emptyPlaylist")} />
  );
}
