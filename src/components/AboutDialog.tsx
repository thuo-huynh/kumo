/** What is written about a song, and the songs around it. Asks the web, so only once it is opened. */
import { useQuery, useQueryClient } from "@tanstack/react-query";
import { useState } from "react";
import { useTranslation } from "react-i18next";
import { useNavigate } from "react-router";
import LinkIcon from "../assets/icons/external-link.svg?react";
import { api, toApiError, type Related, type Track } from "../lib/api";
import { showsApi } from "../lib/shows";
import { useFail } from "../lib/useFail";
import { usePlayer } from "../player/store";
import { useUi } from "../stores/ui";
import { ErrorState, Skeleton } from "./PageState";
import { caps, Modal, smallButton } from "./ui";

const close = () => useUi.setState({ aboutTrack: null });

/** Plays the Catalog's copy of the song, or searches for it when there is no sure one. */
function useOpenSong() {
  const client = useQueryClient();
  const navigate = useNavigate();
  return async ({ title, artists }: Related) => {
    const track = await client.fetchQuery({ queryKey: ["songNamed", title, artists], queryFn: () => api.songNamed(title, artists), retry: false });
    // Closed while it was looked for: the user has moved on.
    if (!useUi.getState().aboutTrack) return;
    close();
    if (track) return usePlayer.getState().playQueue([track]);
    useUi.setState({ nowPlaying: false });
    navigate(`/search?q=${encodeURIComponent([title, ...artists.slice(0, 1)].join(" "))}`);
  };
}

function Details({ track }: { track: Track }) {
  const { t } = useTranslation();
  const about = useQuery({ queryKey: ["about", track.videoId], queryFn: () => api.songAbout(track) });
  const openSong = useOpenSong();
  const fail = useFail();
  const [looking, setLooking] = useState<Related | null>(null);
  if (about.isPending) return <Skeleton />;
  if (about.error) return <ErrorState error={toApiError(about.error)} retry={() => void about.refetch()} />;
  const { description, url, related, relatedFrom } = about.data;
  const kinds = new Map<Related["kind"], Related[]>();
  for (const song of related) kinds.set(song.kind, [...(kinds.get(song.kind) ?? []), song]);
  const sources = [
    (description || relatedFrom === "genius") && "Genius",
    relatedFrom === "musicbrainz" && "MusicBrainz",
  ].filter(Boolean);
  return (
    <div className="flex flex-col gap-5">
      {!description && related.length === 0 && <p className="text-fg-secondary">{t("about.none")}</p>}
      {description && <p className="text-[15px] leading-relaxed whitespace-pre-line select-text wrap-anywhere">{description}</p>}
      {[...kinds].map(([kind, songs]) => (
        <section key={kind} aria-label={t(`about.${kind}`)}>
          <h3 className={caps}>{t(`about.${kind}`)}</h3>
          <ul className="-mx-2.5 mt-1">
            {songs.map((song) => (
              <li key={`${song.title} ${song.artists.join()}`}>
                <button
                  type="button"
                  disabled={looking !== null}
                  aria-busy={looking === song}
                  className="flex w-full flex-col rounded-control px-2.5 py-2 text-left hover:bg-overlay-hover disabled:opacity-60"
                  onClick={() => {
                    setLooking(song);
                    void openSong(song)
                      .catch(fail)
                      .finally(() => setLooking(null));
                  }}
                >
                  <span className="font-semibold wrap-anywhere">{song.title}</span>
                  <span className="text-[13px] text-fg-secondary wrap-anywhere">{song.artists.join(", ")}</span>
                </button>
              </li>
            ))}
          </ul>
        </section>
      ))}
      {url && (
        <button type="button" className={`self-start ${smallButton}`} onClick={() => void showsApi.openLink(url).catch(fail)}>
          <LinkIcon aria-hidden className="size-4" />
          {t("about.open")}
        </button>
      )}
      <p className="text-[13px] text-fg-secondary">
        {sources.length > 0 && `${t("about.source", { names: sources.join(", ") })} `}
        {t("about.sent")}
      </p>
    </div>
  );
}

export function AboutDialog() {
  const { t } = useTranslation();
  const track = useUi((s) => s.aboutTrack);
  return (
    <Modal open={!!track} onClose={close} title={t("about.title")} about={track && [track.title, track.artists.join(", ")].filter(Boolean).join(" · ")}>
      {track && <Details key={track.videoId} track={track} />}
    </Modal>
  );
}
