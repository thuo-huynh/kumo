/** "Wrong audio?": pick another video to play for a Track. Kumo remembers the choice. */
import { useQuery } from "@tanstack/react-query";
import { Dialog } from "radix-ui";
import { useTranslation } from "react-i18next";
import { api, toApiError, type Track } from "../lib/api";
import { currentTrack } from "../lib/queue";
import { usePlayer } from "../player/store";
import { toast, useUi } from "../stores/ui";
import { formatTime } from "./TrackList";
import { dialogContent, dialogOverlay, secondaryButton } from "./ui";
import { ErrorState, Skeleton } from "./PageState";

function Choices({ track }: { track: Track }) {
  const { t } = useTranslation();
  const query = `${track.title} ${track.artists[0] ?? ""}`;
  const found = useQuery({ queryKey: ["source", query], queryFn: () => api.search(query, "songs") });
  const current = useQuery({ queryKey: ["sourceOf", track.videoId], queryFn: () => api.source(track.videoId), gcTime: 0 });

  const choose = async (sourceId: string | null) => {
    try {
      await api.setSource(track.videoId, sourceId);
      useUi.setState({ sourceTrack: null });
      const player = usePlayer.getState();
      // The Track that is playing changes to the new audio at once.
      if (currentTrack(player.queue)?.videoId === track.videoId) player.retry();
      toast(t("source.changed"));
    } catch (error) {
      toast(t(`error.${toApiError(error).code}`), "error");
    }
  };

  return (
    <>
      {found.isPending && <Skeleton />}
      {found.error && <ErrorState error={toApiError(found.error)} retry={() => void found.refetch()} />}
      <ul className="my-3 max-h-72 overflow-y-auto">
        {found.data?.songs.map((song) => (
          <li key={song.videoId}>
            <button
              type="button"
              aria-current={song.videoId === current.data ? "true" : undefined}
              className="flex h-12 w-full items-center gap-3 rounded-control px-3 text-left hover:bg-overlay-hover aria-current:bg-overlay-selected"
              onClick={() => void choose(song.videoId)}
            >
              <span className="min-w-0 flex-1">
                <span className="block truncate">{song.title}</span>
                <span className="block truncate text-[13px] text-fg-secondary">{song.artists.join(", ")}</span>
              </span>
              <span className="font-mono text-[12px] text-fg-secondary">
                {song.durationSec ? formatTime(song.durationSec) : ""}
              </span>
            </button>
          </li>
        ))}
      </ul>
      <button type="button" className={secondaryButton} onClick={() => void choose(null)}>
        {t("source.reset")}
      </button>
    </>
  );
}

export function SourceDialog() {
  const { t } = useTranslation();
  const track = useUi((s) => s.sourceTrack);
  return (
    <Dialog.Root open={!!track} onOpenChange={(open) => !open && useUi.setState({ sourceTrack: null })}>
      <Dialog.Portal>
        <Dialog.Overlay className={dialogOverlay} />
        <Dialog.Content className={dialogContent} aria-describedby={undefined}>
          <Dialog.Title className="font-display text-[18px] font-bold">
            {t("source.title", { title: track?.title })}
          </Dialog.Title>
          {track && <Choices track={track} />}
        </Dialog.Content>
      </Dialog.Portal>
    </Dialog.Root>
  );
}
