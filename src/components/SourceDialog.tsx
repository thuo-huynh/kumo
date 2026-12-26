/** "Wrong audio?": pick another video to play for a Track, by searching or by its link. Kumo remembers the choice. */
import { useQuery } from "@tanstack/react-query";
import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import PlayIcon from "../assets/icons/play.svg?react";
import StopIcon from "../assets/icons/stop.svg?react";
import { api, toApiError, type Track } from "../lib/api";
import { parseLink } from "../lib/links";
import { currentTrack } from "../lib/queue";
import { useFail } from "../lib/useFail";
import { preview, usePreview } from "../player/preview";
import { usePlayer } from "../player/store";
import { toast, useUi } from "../stores/ui";
import { Cover } from "./Cover";
import { formatTime } from "../lib/formatTime";
import { ErrorState, Skeleton } from "./PageState";
import { caps, IconButton, Modal, SearchField, secondaryButton, smallButton } from "./ui";

const DEBOUNCE_MS = 400;
const isLink = (text: string) => /^(https?:\/\/|www\.|(m\.|music\.)?youtu(be\.com|\.be)\b)/i.test(text.trim());

/** The video a pasted link is for; links come with or without their `https://`. */
function linked(text: string) {
  const link = parseLink(/^https?:/i.test(text.trim()) ? text.replace(/^\s*http:/i, "https:") : `https://${text.trim()}`);
  return link?.kind === "track" ? link.id : null;
}

function useFound(query: string) {
  const video = isLink(query) ? linked(query) : null;
  const wrong = isLink(query) && !video;
  const found = useQuery({
    queryKey: ["source", query],
    enabled: query !== "" && !wrong,
    retry: false,
    queryFn: async () => {
      if (video) return [await api.track(video)];
      // Songs first; other uploads, such as live ones, are only among the videos.
      const [songs, videos] = await Promise.allSettled([api.search(query, "songs"), api.videos(query)]);
      if (songs.status === "rejected" && videos.status === "rejected") throw songs.reason;
      const all = [...(songs.status === "fulfilled" ? songs.value.songs : []), ...(videos.status === "fulfilled" ? videos.value : [])];
      return all.filter((x, i) => all.findIndex((y) => y.videoId === x.videoId) === i);
    },
  });
  return { ...found, wrong };
}

function Choices({ track }: { track: Track }) {
  const { t } = useTranslation();
  const [text, setText] = useState(`${track.title} ${track.artists[0] ?? ""}`.trim());
  const [query, setQuery] = useState(text);
  const trying = usePreview((s) => s.track?.videoId);
  const fail = useFail();
  useEffect(() => {
    const timer = setTimeout(() => setQuery(text.trim()), DEBOUNCE_MS);
    return () => clearTimeout(timer);
  }, [text]);
  useEffect(() => () => preview.stop(), []);
  const found = useFound(query);
  const current = useQuery({ queryKey: ["sourceOf", track.videoId], queryFn: () => api.source(track.videoId), gcTime: 0 });

  const listen = (song: Track) => {
    if (trying === song.videoId) preview.stop();
    // The beginning tells one recording from another.
    else void preview.start(song, 0);
  };
  const choose = async (sourceId: string | null) => {
    try {
      await api.setSource(track.videoId, sourceId);
      useUi.setState({ sourceTrack: null });
      const player = usePlayer.getState();
      // The Track that is playing changes to the new audio at once.
      if (currentTrack(player.queue)?.videoId === track.videoId) player.retry();
      toast(t("source.changed"));
    } catch (error) {
      fail(error);
    }
  };

  return (
    <>
      <div className="mb-4 flex items-center gap-3.5">
        <Cover url={track.thumbnailUrl} size={48} alt="" />
        <div className="min-w-0">
          <div className="truncate font-semibold">{track.title}</div>
          <div className="truncate text-[13px] text-fg-secondary">
            {[track.artists.join(", "), track.durationSec > 0 && formatTime(track.durationSec)].filter(Boolean).join(" · ")}
          </div>
        </div>
      </div>
      <SearchField className="w-full" aria-label={t("sourcePage.search")} placeholder={t("sourcePage.search")} value={text} onChange={(e) => setText(e.target.value)} />
      <div className="mt-4 min-h-40">
        {found.wrong ? (
          <p role="alert" className="font-semibold text-status-error">
            {t("sourcePage.badLink")}
          </p>
        ) : found.isLoading ? (
          <Skeleton />
        ) : found.error ? (
          <ErrorState error={toApiError(found.error)} retry={() => void found.refetch()} />
        ) : found.data?.length === 0 ? (
          <p className="text-fg-secondary">{t("search.empty")}</p>
        ) : (
          <ul className="-mx-3 max-h-[min(44vh,380px)] overflow-y-auto">
            {found.data?.map((song) => {
              const using = song.videoId === current.data;
              return (
                <li
                  key={song.videoId}
                  aria-current={using ? "true" : undefined}
                  className={`flex min-h-[60px] items-center gap-3 rounded-surface px-3 py-1.5 ${using ? "bg-accent-tint" : "hover:bg-overlay-hover"}`}
                >
                  <Cover url={song.thumbnailUrl} size={42} alt="" />
                  <span className="min-w-0 flex-1">
                    <span className="block truncate font-semibold">{song.title}</span>
                    <span className="block truncate text-[13px] text-fg-secondary">
                      {[song.artists.join(", "), song.durationSec > 0 && formatTime(song.durationSec)].filter(Boolean).join(" · ")}
                    </span>
                  </span>
                  <IconButton label={t(trying === song.videoId ? "sourcePage.stop" : "sourcePage.try", { title: song.title })} onClick={() => listen(song)}>
                    {trying === song.videoId ? <StopIcon className="size-4" /> : <PlayIcon className="size-4" />}
                  </IconButton>
                  {using ? (
                    <span className={`${caps} !text-accent`}>{t("sourcePage.using")}</span>
                  ) : (
                    <button type="button" aria-label={t("sourcePage.useThis", { title: song.title })} className={smallButton} onClick={() => void choose(song.videoId)}>
                      {t("sourcePage.use")}
                    </button>
                  )}
                </li>
              );
            })}
          </ul>
        )}
      </div>
      <div className="mt-5 flex flex-wrap items-center justify-between gap-3">
        <span className="text-[13px] text-fg-secondary">{t("sourcePage.remembers")}</span>
        <button type="button" className={secondaryButton} onClick={() => void choose(null)}>
          {t("source.reset")}
        </button>
      </div>
    </>
  );
}

export function SourceDialog() {
  const { t } = useTranslation();
  const track = useUi((s) => s.sourceTrack);
  return (
    <Modal open={!!track} onClose={() => useUi.setState({ sourceTrack: null })} title={t("sourcePage.title")} className="!w-[620px]">
      {track && <Choices key={track.videoId} track={track} />}
    </Modal>
  );
}
