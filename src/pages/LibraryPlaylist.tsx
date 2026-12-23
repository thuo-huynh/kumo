import { useTranslation } from "react-i18next";
import { useState } from "react";
import { useParams } from "react-router";
import SmartIcon from "../assets/icons/shuffle-smart.svg?react";
import { enhance, playNow, suggestionsWanted } from "../lib/queue";
import { radioApi } from "../lib/radio";
import { toast } from "../stores/ui";
import { api, toApiError, type Track } from "../lib/api";
import { useLibraryMutation, useLiked, usePlaylist, useToggleLiked } from "../lib/queries";
import { Empty, ErrorState, Skeleton } from "../components/PageState";
import { KeepButton } from "../components/Downloads";
import { ExportMenu } from "../components/ExportMenu";
import { SmartReorder } from "../components/SmartReorder";
import { PlayButtons, TrackList } from "../components/TrackList";
import { PageTitle, secondaryButton } from "../components/ui";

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
      <SmartIcon className="size-3.5" />
      {t("radio.enhance")}
    </button>
  );
}

export function Liked() {
  const { t } = useTranslation();
  const { data, error, refetch } = useLiked();
  const tracks = data ?? [];
  const reorder = useLibraryMutation((ids: string[]) => api.reorderPlaylist("liked", ids));
  const unlike = useToggleLiked();
  const enhanced = useEnhanced(tracks);
  return (
    <>
      <PageTitle>{t("library.liked")}</PageTitle>
      <div className="my-4 flex flex-wrap gap-2">
        <PlayButtons tracks={enhanced.shown} />
        <EnhanceButton enhanced={enhanced} empty={!tracks.length} />
        <KeepButton owner="playlist:liked" name={t("library.liked")} tracks={tracks} />
        <ExportMenu name={t("library.liked")} tracks={tracks} />
      </div>
      <div className="mb-4">
        <SmartReorder
          list="playlist:liked"
          tracks={tracks}
          reorder={(ordered) => reorder.mutate(ordered.map((x) => x.videoId))}
        />
      </div>
      {error ? (
        <ErrorState error={toApiError(error)} retry={() => void refetch()} />
      ) : !data ? (
        <Skeleton />
      ) : data.length === 0 ? (
        <Empty text={t("library.emptyLiked")} />
      ) : (
        <TrackList
          tracks={enhanced.shown}
          // Only suggestions need a way out; a Liked Track has its heart.
          onRemove={
            enhanced.on
              ? (track) => (track.suggested ? enhanced.dismiss(track) : unlike.mutate(track))
              : undefined
          }
        />
      )}
    </>
  );
}

export default function LibraryPlaylist() {
  const id = useParams().id!;
  return <Page key={id} id={id} />;
}

function Page({ id }: { id: string }) {
  const { t } = useTranslation();
  const { data, error, refetch } = usePlaylist(id);
  const reorder = useLibraryMutation((ids: string[]) => api.reorderPlaylist(id, ids));
  const remove = useLibraryMutation((track: Track) => api.removeFromPlaylist(id, track.videoId));
  const enhanced = useEnhanced(data?.tracks ?? []);
  if (error) return <ErrorState error={toApiError(error)} retry={() => void refetch()} />;
  if (!data) return <Skeleton />;
  const { playlist, tracks } = data;
  return (
    <>
      <PageTitle>{playlist.name}</PageTitle>
      <p className="mt-1 text-fg-secondary">{t("track.count", { count: tracks.length })}</p>
      <div className="my-4 flex flex-wrap gap-2">
        <PlayButtons tracks={enhanced.shown} />
        <EnhanceButton enhanced={enhanced} empty={!tracks.length} />
        <KeepButton owner={`playlist:${id}`} name={playlist.name} tracks={tracks} />
        <ExportMenu name={playlist.name} tracks={tracks} />
      </div>
      <div className="mb-4">
        <SmartReorder
          list={`playlist:${id}`}
          tracks={tracks}
          reorder={(ordered) => reorder.mutate(ordered.map((x) => x.videoId))}
        />
      </div>
      {tracks.length === 0 ? (
        <Empty text={t("library.emptyPlaylist")} />
      ) : (
        <TrackList
          tracks={enhanced.shown}
          // Moving is for the playlist's own order, so not while suggestions are in it.
          onMove={enhanced.on ? undefined : (from, to) => {
            const ids = tracks.map((x) => x.videoId);
            ids.splice(to, 0, ...ids.splice(from, 1));
            reorder.mutate(ids);
          }}
          onRemove={(track) => (track.suggested ? enhanced.dismiss(track) : remove.mutate(track))}
        />
      )}
    </>
  );
}
