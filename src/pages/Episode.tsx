/** One episode, or one chapter of a book: what was said, what it is about, and its Chapters. */
import { useQuery } from "@tanstack/react-query";
import { useState } from "react";
import { useTranslation } from "react-i18next";
import { Link, useParams } from "react-router";
import CheckIcon from "../assets/icons/check.svg?react";
import DownloadIcon from "../assets/icons/download.svg?react";
import DownloadedIcon from "../assets/icons/downloaded.svg?react";
import { CollectionHeader } from "../components/CollectionHeader";
import { useDownloadAction } from "../components/Downloads";
import { ErrorState, Skeleton } from "../components/PageState";
import { Notes, SpeedSelect, Timed } from "../components/Spoken";
import { PlayCircle } from "../components/TrackList";
import { formatTime } from "../lib/formatTime";
import { TrackMenu } from "../components/TrackMenu";
import { chip, IconButton, SectionTitle, SwitchRow } from "../components/ui";
import { toApiError } from "../lib/api";
import { downloadsApi, useDownloads } from "../lib/downloads";
import { currentTrack } from "../lib/queue";
import { saveSettings } from "../lib/saveSettings";
import { setHeard, showsApi, useHeard, type PartDetails } from "../lib/shows";
import { usePlayer } from "../player/store";
import { useSettings } from "../stores/settings";

function Page({ part }: { part: PartDetails }) {
  const { t, i18n } = useTranslation();
  const { track, publishedAt, chapters, transcript, notes, people } = part;
  const id = track.videoId;
  const heard = useHeard((s) => s[id]);
  const live = usePlayer((s) => currentTrack(s.queue)?.videoId === id);
  const downloaded = useDownloads((s) => id in s.downloads);
  const act = useDownloadAction();
  const { trimSilence, voiceBoost, audioEngine } = useSettings();
  const native = audioEngine === "native";
  const [tab, setTab] = useState<"transcript" | "notes">(transcript.length ? "transcript" : "notes");

  const play = () => (live ? usePlayer.getState().toggle() : usePlayer.getState().playQueue([track]));
  /** Plays from there, whether or not this is what plays now. */
  const seek = (sec: number) => {
    if (live) return usePlayer.getState().seek(sec);
    void setHeard(id, { positionSec: sec, played: false });
    usePlayer.getState().playQueue([track]);
  };
  const left =
    heard && !heard.played && heard.positionSec > 0 && track.durationSec
      ? t("shows.left", { time: formatTime(Math.max(track.durationSec - heard.positionSec, 0)) })
      : heard?.played
        ? t("shows.played")
        : "";
  return (
    <>
      <CollectionHeader
        kind="album"
        title={track.title}
        cover={track.thumbnailUrl}
        over={track.album?.browseId ? <Link to={`/album/${track.album.browseId}`} className="hover:underline">{track.album.title}</Link> : track.artists.join(", ")}
        meta={[track.durationSec > 0 && formatTime(track.durationSec), publishedAt && new Date(publishedAt).toLocaleDateString(i18n.language, { dateStyle: "medium" }), left]
          .filter(Boolean)
          .join(" · ")}
      >
        <PlayCircle label={t("track.play", { title: track.title })} onClick={play} />
        <SpeedSelect />
        <IconButton
          ring
          label={t(downloaded ? "downloads.remove" : "downloads.get")}
          active={downloaded}
          onClick={() => void act(downloaded ? downloadsApi.remove([id]) : downloadsApi.add([track]))}
        >
          {downloaded ? <DownloadedIcon className="size-[18px]" /> : <DownloadIcon className="size-[18px]" />}
        </IconButton>
        <IconButton
          ring
          label={t(heard?.played ? "shows.markUnplayed" : "shows.markPlayed")}
          active={heard?.played ?? false}
          onClick={() => void setHeard(id, { positionSec: 0, played: !heard?.played })}
        >
          <CheckIcon className="size-[18px]" />
        </IconButton>
        <TrackMenu track={track} className="!size-[42px] border border-hairline-control" />
      </CollectionHeader>
      <div className="grid gap-x-11 gap-y-9 min-[1100px]:grid-cols-[minmax(0,1.7fr)_minmax(0,1fr)]">
        <section className="min-w-0" aria-label={t(`shows.${tab}`)}>
          {transcript.length > 0 && (
            <div className="mb-5 flex gap-2">
              {(["transcript", "notes"] as const).map((name) => (
                <button key={name} type="button" aria-pressed={tab === name} className={chip} onClick={() => setTab(name)}>
                  {t(`shows.${name}`)}
                </button>
              ))}
            </div>
          )}
          {tab === "transcript" ? (
            <div className="-mx-3 max-h-[70vh] overflow-y-auto">
              <Timed live={live} seek={seek} lines={transcript.map((s) => ({ startSec: s.startSec, head: s.speaker, text: s.text }))} />
            </div>
          ) : (
            <>
              {people.length > 0 && <p className="mb-3 text-fg-secondary">{t("shows.people", { names: people.join(", ") })}</p>}
              {notes.length ? <Notes lines={notes} seek={seek} /> : <p className="text-fg-secondary">{t("shows.noNotes")}</p>}
            </>
          )}
        </section>
        <aside className="min-w-0">
          {chapters.length > 0 && (
            <section aria-label={t("shows.chapters")} className="mb-4">
              <SectionTitle>{t("shows.chapters")}</SectionTitle>
              <div className="-mx-3 max-h-[46vh] overflow-y-auto">
                <Timed live={live} seek={seek} lines={chapters.map((c) => ({ startSec: c.startSec, text: c.title }))} />
              </div>
            </section>
          )}
          <SwitchRow label={t("shows.trimSilence")} hint={native ? undefined : t("shows.nativeOnly")} disabled={!native} checked={trimSilence} onChange={(on) => saveSettings({ trimSilence: on })} />
          <SwitchRow label={t("shows.voiceBoost")} hint={native ? undefined : t("shows.nativeOnly")} disabled={!native} checked={voiceBoost} onChange={(on) => saveSettings({ voiceBoost: on })} />
        </aside>
      </div>
    </>
  );
}

export default function Episode() {
  const id = useParams().id!;
  const { data, error, refetch } = useQuery({ queryKey: ["shows", "details", id], queryFn: () => showsApi.details(id), staleTime: Infinity, retry: false });
  if (error) return <ErrorState error={toApiError(error)} retry={() => void refetch()} />;
  return data ? <Page key={id} part={data} /> : <Skeleton />;
}
