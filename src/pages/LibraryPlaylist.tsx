import { useTranslation } from "react-i18next";
import { useParams } from "react-router";
import { api, toApiError, type Track } from "../lib/api";
import { useLibraryMutation, useLiked, usePlaylist } from "../lib/queries";
import { Empty, ErrorState, Skeleton } from "../components/PageState";
import { SmartReorder } from "../components/SmartReorder";
import { PlayButtons, TrackList } from "../components/TrackList";
import { PageTitle } from "../components/ui";

export function Liked() {
  const { t } = useTranslation();
  const { data, error, refetch } = useLiked();
  return (
    <>
      <PageTitle>{t("library.liked")}</PageTitle>
      <div className="my-4">
        <PlayButtons tracks={data ?? []} />
      </div>
      {error ? (
        <ErrorState error={toApiError(error)} retry={() => void refetch()} />
      ) : !data ? (
        <Skeleton />
      ) : data.length === 0 ? (
        <Empty text={t("library.emptyLiked")} />
      ) : (
        <TrackList tracks={data} />
      )}
    </>
  );
}

export default function LibraryPlaylist() {
  const { t } = useTranslation();
  const id = useParams().id!;
  const { data, error, refetch } = usePlaylist(id);
  const reorder = useLibraryMutation((ids: string[]) => api.reorderPlaylist(id, ids));
  const remove = useLibraryMutation((track: Track) => api.removeFromPlaylist(id, track.videoId));
  if (error) return <ErrorState error={toApiError(error)} retry={() => void refetch()} />;
  if (!data) return <Skeleton />;
  const { playlist, tracks } = data;
  return (
    <>
      <PageTitle>{playlist.name}</PageTitle>
      <p className="mt-1 text-fg-secondary">{t("track.count", { count: tracks.length })}</p>
      <div className="my-4">
        <PlayButtons tracks={tracks} />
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
          tracks={tracks}
          onMove={(from, to) => {
            const ids = tracks.map((x) => x.videoId);
            ids.splice(to, 0, ...ids.splice(from, 1));
            reorder.mutate(ids);
          }}
          onRemove={(track) => remove.mutate(track)}
        />
      )}
    </>
  );
}
