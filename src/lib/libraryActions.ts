/** Changes to the Library and the Queue that can be taken back. */
import { useQueryClient } from "@tanstack/react-query";
import { useTranslation } from "react-i18next";
import { usePlayer } from "../player/store";
import { toast } from "../stores/ui";
import { api, type Playlist, type Track } from "./api";
import i18n from "./i18n";
import { useLibraryMutation } from "./queries";
import { useFail } from "./useFail";

/** Runs a change back, then shows the Library as it is. */
function useUndo() {
  const client = useQueryClient();
  const fail = useFail();
  return (back: () => Promise<unknown>) => ({
    label: i18n.t("undo.undo"),
    run: () => back().then(() => client.invalidateQueries({ queryKey: ["library"] }), fail),
  });
}

type Target = Pick<Playlist, "id" | "name" | "isLiked">;

/** Adds to a Library playlist or Liked Songs, and says so with a way back. */
export function useAddToPlaylist(done?: () => void) {
  const { t } = useTranslation();
  const undo = useUndo();
  return useLibraryMutation(
    async ({ playlist, track }: { playlist: Target; track: Track }) => {
      if (!playlist.isLiked) return api.addToPlaylist(playlist.id, track);
      const liked = await api.likedList();
      if (liked.some((x) => x.videoId === track.videoId)) return false;
      await api.toggleLiked(track);
      return true;
    },
    (added, { playlist, track }) => {
      const name = playlist.isLiked ? t("library.liked") : playlist.name;
      const back = () => (playlist.isLiked ? api.toggleLiked(track) : api.removeFromPlaylist(playlist.id, track.videoId));
      if (added) toast(t("library.added", { name }), "info", undo(back));
      else toast(t("library.exists", { name }));
      done?.();
    },
  );
}

/** Takes a Track out of a Library playlist; Undo puts it back in the very place it had. */
export function useRemoveFromPlaylist({ id, name }: { id: string; name: string }) {
  const { t } = useTranslation();
  const undo = useUndo();
  return useLibraryMutation(
    async (track: Track) => {
      const before = (await api.playlist(id)).tracks.map((x) => x.videoId);
      await api.removeFromPlaylist(id, track.videoId);
      return before.indexOf(track.videoId);
    },
    (at, track) => {
      const back = async () => {
        await api.addToPlaylist(id, track);
        const ids = (await api.playlist(id)).tracks.map((x) => x.videoId).filter((x) => x !== track.videoId);
        await api.reorderPlaylist(id, ids.toSpliced(at < 0 ? ids.length : at, 0, track.videoId));
      };
      toast(t("undo.removed", { title: track.title, name }), "info", undo(back));
    },
  );
}

export function removeFromQueue(position: number) {
  const { queue, activeQueue, removeAt, putBack } = usePlayer.getState();
  const item = queue.order[position];
  const track = queue.items[item];
  if (!track) return;
  removeAt(position);
  toast(i18n.t("undo.removedQueue", { title: track.title }), "info", {
    label: i18n.t("undo.undo"),
    run: () => putBack(activeQueue, track, position, item),
  });
}
