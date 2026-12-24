/** Parts shared by podcasts and audiobooks: rows, notes, and what Now Playing shows. */
import { useQuery } from "@tanstack/react-query";
import { useEffect, useRef } from "react";
import { useTranslation } from "react-i18next";
import { Link } from "react-router";
import CheckIcon from "../assets/icons/check.svg?react";
import PlayIcon from "../assets/icons/play.svg?react";
import type { Track } from "../lib/api";
import { needsNetwork, useDownloads } from "../lib/downloads";
import { originOf } from "../lib/origin";
import { currentTrack } from "../lib/queue";
import { isSpoken, setHeard, showsApi, useHeard, type NotePiece, type Part, type PartDetails, type Transcript } from "../lib/shows";
import { SPEEDS, speedOf } from "../lib/speed";
import { usePlayer, useProgress } from "../player/store";
import { updateSettings, useSettings } from "../stores/settings";
import { Cover } from "./Cover";
import { DownloadMark } from "./Downloads";
import { formatTime } from "../lib/formatTime";
import { TrackMenu } from "./TrackMenu";
import { chip, IconButton, select } from "./ui";
import { VirtualList } from "./VirtualList";

export function PartRow({ part, play }: { part: Part; play: () => void }) {
  const { t, i18n } = useTranslation();
  const { track, publishedAt } = part;
  const heard = useHeard((s) => s[track.videoId]);
  const playing = usePlayer((s) => currentTrack(s.queue)?.videoId === track.videoId);
  const stuck = useDownloads((s) => needsNetwork(track, s));
  const begun = heard && !heard.played && heard.positionSec > 0;
  const facts = [
    publishedAt && new Date(publishedAt).toLocaleDateString(i18n.language, { dateStyle: "medium" }),
    heard?.played
      ? t("shows.played")
      : begun && track.durationSec
        ? t("shows.left", { time: formatTime(Math.max(track.durationSec - heard.positionSec, 0)) })
        : track.durationSec > 0 && formatTime(track.durationSec),
  ];
  return (
    <div
      className={`group flex h-[72px] items-center gap-3.5 rounded-surface border-b border-hairline-subtle px-2 hover:bg-overlay-hover ${stuck ? "opacity-50" : ""}`}
    >
      <button
        type="button"
        aria-label={t("track.play", { title: track.title })}
        className="relative shrink-0"
        onClick={play}
      >
        <Cover url={track.thumbnailUrl} size={48} alt="" />
        <PlayIcon className="absolute inset-0 m-auto hidden size-4 rounded-full bg-overlay-scrim-heavy group-hover:block" />
      </button>
      <div className="min-w-0 flex-1">
        <div className={`truncate font-semibold ${playing ? "text-accent" : heard?.played ? "text-fg-secondary" : ""}`}>
          <Link to={`/episode/${track.videoId}`} className="hover:underline">
            {track.title}
          </Link>
        </div>
        <div className="truncate text-[13px] text-fg-secondary">{facts.filter(Boolean).join(" · ")}</div>
      </div>
      <DownloadMark track={track} />
      <IconButton
        label={t(heard?.played ? "shows.markUnplayed" : "shows.markPlayed")}
        active={heard?.played ?? false}
        onClick={() => void setHeard(track.videoId, { positionSec: 0, played: !heard?.played })}
      >
        <CheckIcon className="size-4" />
      </IconButton>
      <TrackMenu track={track} />
    </div>
  );
}

/** `onward` plays the parts after the chosen one too, as in a book. */
export function PartList({ parts, onward = false }: { parts: Part[]; onward?: boolean }) {
  const play = (index: number) => {
    const { playQueue } = usePlayer.getState();
    if (onward)
      playQueue(
        parts.map((p) => p.track),
        index,
      );
    else playQueue([parts[index].track]);
  };
  return (
    <VirtualList
      count={parts.length}
      rowHeight={72}
      row={(index) => <PartRow part={parts[index]} play={() => play(index)} />}
    />
  );
}

const TIME = /(\b\d{1,2}(?::\d{2}){1,2}\b)/;
const secondsOf = (time: string) => time.split(":").reduce((total, part) => total * 60 + Number(part), 0);

/** Notes as plain words and links; a time in them leads there when `seek` is given. */
export function Notes({ lines, seek }: { lines: NotePiece[][]; seek?: (sec: number) => void }) {
  const words = (piece: NotePiece, key: number) => {
    if (piece.href) {
      const { href } = piece;
      return (
        <button
          key={key}
          type="button"
          title={href}
          className="text-left text-accent hover:underline"
          onClick={() => void showsApi.openLink(href)}
        >
          {piece.text}
        </button>
      );
    }
    if (!seek) return <span key={key}>{piece.text}</span>;
    return piece.text.split(TIME).map((text, i) =>
      i % 2 ? (
        <button
          key={`${key} ${i}`}
          type="button"
          className="font-mono text-accent"
          onClick={() => seek(secondsOf(text))}
        >
          {text}
        </button>
      ) : (
        text
      ),
    );
  };
  return (
    <div className="flex max-w-[70ch] flex-col gap-2 text-[14px] leading-relaxed wrap-anywhere text-fg-secondary select-text">
      {lines.map((line, i) => (
        <p key={i}>{line.map(words)}</p>
      ))}
    </div>
  );
}

const PARTS = ["chapters", "transcript", "notes"] as const;
export type SpokenTab = (typeof PARTS)[number];

const useDetails = (id: string, enabled = true) =>
  useQuery({
    queryKey: ["shows", "details", id],
    queryFn: () => showsApi.details(id),
    enabled,
    staleTime: Infinity,
    retry: false,
  }).data;

/** What there is to show of a part, for the tabs of Now Playing; none for what is not spoken. */
export function useSpokenTabs(id: string | undefined): SpokenTab[] {
  const spoken = !!id && isSpoken(id);
  const data = useDetails(id ?? "", spoken);
  if (!spoken) return [];
  const has = { chapters: !!data?.chapters.length, transcript: mayHaveTranscript(data ?? { transcript: [] }, id), notes: true };
  return PARTS.filter((name) => has[name]);
}

/** Moves with what is heard; the line being heard is kept in view. */
export function Timed({
  lines,
  seek,
  live = true,
}: {
  lines: { startSec: number; head?: string | null; text: string }[];
  seek: (s: number) => void;
  /** Whether these are of what is playing. */
  live?: boolean;
}) {
  const active = useProgress((s) => (live ? lines.findLastIndex((x) => x.startSec <= s.positionSec + 0.1) : -1));
  const list = useRef<HTMLOListElement>(null);
  useEffect(() => {
    const line = list.current?.children[active];
    const box = line?.closest(".overflow-y-auto");
    if (!line || !box) return;
    // In the middle, to read what comes next; and only this list, not the page around it.
    const [at, around] = [line.getBoundingClientRect(), box.getBoundingClientRect()];
    box.scrollTop += at.top + at.height / 2 - (around.top + around.height / 2);
  }, [active]);
  return (
    <ol ref={list}>
      {lines.map((line, i) => (
        <li key={i}>
          {line.head && line.head !== lines[i - 1]?.head && (
            <span className="mt-3 block px-3 text-[13px] font-semibold text-fg-primary">{line.head}</span>
          )}
          <button
            type="button"
            aria-current={i === active ? "true" : undefined}
            className={`flex w-full gap-4 rounded-surface px-3 py-2 text-left text-[15px] hover:bg-overlay-hover ${
              i === active ? "bg-accent-tint font-semibold text-fg-primary" : "text-fg-secondary"
            }`}
            onClick={() => seek(line.startSec)}
          >
            <span className="w-14 shrink-0 font-mono text-[12px] leading-6 text-fg-secondary">
              {formatTime(line.startSec)}
            </span>
            <span>{line.text}</span>
          </button>
        </li>
      ))}
    </ol>
  );
}

/** An audiobook has no transcript, and nothing to look for one with. */
export const mayHaveTranscript = (part: Pick<PartDetails, "transcript">, id: string) =>
  part.transcript.length > 0 || originOf(id) === "podcast";

/** What is said, from the feed or else from YouTube; looked for only once this is shown. Fills a column of limited height, and scrolls in it. */
export function TranscriptLines({
  id,
  details,
  seek,
  live,
}: {
  id: string;
  details: Transcript;
  seek: (s: number) => void;
  live?: boolean;
}) {
  const { t } = useTranslation();
  const own = details.transcript.length > 0;
  const { data, isFetching, isError, refetch } = useQuery({
    queryKey: ["shows", "captions", id],
    queryFn: () => showsApi.captions(id),
    enabled: !own,
    staleTime: Infinity,
    retry: false,
  });
  const { transcript, captionsOf } = own ? details : (data ?? details);
  if (transcript.length)
    return (
      <>
        {/* Outside the list, which moves with what is heard and would carry it off. */}
        {captionsOf && (
          <button
            type="button"
            className="mb-2 shrink-0 self-start px-3 text-[12px] text-fg-secondary hover:text-fg-primary hover:underline"
            onClick={() => void showsApi.openLink(`https://www.youtube.com/watch?v=${captionsOf}`)}
          >
            {t("shows.fromYouTube")}
          </button>
        )}
        <div data-scroll className="min-h-0 flex-1 overflow-y-auto">
          <Timed live={live} seek={seek} lines={transcript.map((s) => ({ startSec: s.startSec, head: s.speaker, text: s.text }))} />
        </div>
      </>
    );
  return (
    <div role="status" className="px-3 text-fg-secondary">
      <p>{t(isFetching ? "shows.finding" : isError ? "shows.transcriptFailed" : "shows.noTranscript")}</p>
      {isError && !isFetching && (
        <button type="button" className={`${chip} mt-3`} onClick={() => void refetch()}>
          {t("state.retry")}
        </button>
      )}
    </div>
  );
}

export function SpeedSelect() {
  const { t } = useTranslation();
  const speed = useSettings((s) => s.spokenSpeed) || 100;
  return (
    <select
      aria-label={t("shows.speed")}
      className={select}
      value={speed}
      onChange={(e) => void updateSettings({ spokenSpeed: Number(e.target.value) })}
    >
      {SPEEDS.map((percent) => (
        <option key={percent} value={percent}>
          {speedOf(percent)}×
        </option>
      ))}
    </select>
  );
}

function Controls() {
  const { t } = useTranslation();
  const trim = useSettings((s) => s.trimSilence);
  const boost = useSettings((s) => s.voiceBoost);
  const native = useSettings((s) => s.audioEngine) === "native";
  const jump = (sec: number) => {
    const { positionSec, durationSec } = useProgress.getState();
    usePlayer.getState().seek(Math.min(Math.max(positionSec + sec, 0), durationSec || Infinity));
  };
  return (
    <div className="flex flex-wrap items-center gap-2 pt-4">
      <button type="button" aria-label={t("shows.back")} className={chip} onClick={() => jump(-15)}>
        −15
      </button>
      <button type="button" aria-label={t("shows.forward")} className={chip} onClick={() => jump(30)}>
        +30
      </button>
      <SpeedSelect />
      {(
        [
          ["trimSilence", trim],
          ["voiceBoost", boost],
        ] as const
      ).map(([name, on]) => (
        <button
          key={name}
          type="button"
          aria-pressed={on}
          disabled={!native}
          title={native ? undefined : t("shows.nativeOnly")}
          className={chip}
          onClick={() => void updateSettings({ [name]: !on })}
        >
          {t(`shows.${name}`)}
        </button>
      ))}
    </div>
  );
}

/** Beside the cover, where a song has its lyrics. */
export function SpokenPanel({ track, tab }: { track: Track; tab: SpokenTab }) {
  const { t } = useTranslation();
  const data = useDetails(track.videoId);
  const seek = (sec: number) => usePlayer.getState().seek(sec);
  return (
    <section aria-label={t("shows.content")} className="flex min-h-0 w-full flex-1 flex-col pt-3">
      {/* The rows reach out a little, so that their words stand under the tabs. */}
      <div className="-mx-3 flex min-h-0 flex-1 flex-col">
        {data && tab === "transcript" && <TranscriptLines id={track.videoId} details={data} seek={seek} />}
        {data && tab !== "transcript" && (
          <div key={tab} data-scroll className="min-h-0 flex-1 overflow-y-auto">
            {tab === "chapters" ? (
              <Timed seek={seek} lines={data.chapters.map((c) => ({ startSec: c.startSec, text: c.title }))} />
            ) : (
              <div className="px-3">
                {data.people.length > 0 && (
                  <p className="mb-3 text-[13px] text-fg-secondary">
                    {t("shows.people", { names: data.people.join(", ") })}
                  </p>
                )}
                {data.notes.length ? (
                  <Notes lines={data.notes} seek={seek} />
                ) : (
                  <p className="text-fg-secondary">{t("shows.noNotes")}</p>
                )}
              </div>
            )}
          </div>
        )}
      </div>
      <Controls />
    </section>
  );
}
