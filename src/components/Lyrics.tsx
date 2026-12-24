import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { DropdownMenu } from "radix-ui";
import { useEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import ClockIcon from "../assets/icons/clock.svg?react";
import CloseIcon from "../assets/icons/close.svg?react";
import FolderIcon from "../assets/icons/folder.svg?react";
import KaraokeIcon from "../assets/icons/maximize.svg?react";
import MinusIcon from "../assets/icons/minus.svg?react";
import PlusIcon from "../assets/icons/plus.svg?react";
import ShareIcon from "../assets/icons/share.svg?react";
import SwapIcon from "../assets/icons/swap-match.svg?react";
import { api, toApiError, type LyricLine, type Lyrics, type Track } from "../lib/api";
import { formatTime } from "../lib/formatTime";
import { activeLine } from "../lib/lyrics";
import i18n from "../lib/i18n";
import { saveSettings } from "../lib/saveSettings";
import { useFail } from "../lib/useFail";
import { usePlayer, useProgress } from "../player/store";
import { useSettings } from "../stores/settings";
import { toast } from "../stores/ui";
import { LyricsTiming, PublishDialog } from "./LyricsTiming";
import { ShareDialog } from "./ShareDialog";
import { caps, chip, IconButton, menuContent, menuItem, menuLine, menuPadding, smallButton } from "./ui";

const STEP_MS = 500;
/** Kana, Hangul and Cyrillic; kanji alone are not offered, as they may be Chinese. */
const OTHER_SCRIPT = /[\u3041-\u30ff\uac00-\ud7a3\u0400-\u04ff]/;

const seconds = (ms: number) => (ms / 1000).toLocaleString(i18n.language, { minimumFractionDigits: 1 });

/** Reading the lines in Latin letters. */
function RomanizeChip() {
  const { t } = useTranslation();
  const on = useSettings((s) => s.romanizeLyrics);
  return (
    <button type="button" aria-pressed={on} className={chip} onClick={() => saveSettings({ romanizeLyrics: !on })}>
      {t("lyrics.romanize")}
    </button>
  );
}

/** Which Tracks to pick from, loaded only when the menu opens. */
function Candidates({ track, choose }: { track: Track; choose: (id: number) => void }) {
  const { t } = useTranslation();
  const found = useQuery({
    queryKey: ["lyricsCandidates", track.videoId],
    queryFn: () => api.lyricsCandidates(track),
  });
  if (found.isPending) return <div className="px-3 py-2">{t("lyrics.loading")}</div>;
  if (found.isError) return <div className="px-3 py-2">{t(`error.${toApiError(found.error).code}`)}</div>;
  if (found.data.length === 0) return <div className="px-3 py-2">{t("lyrics.noOther")}</div>;
  return found.data.map((c) => (
    <DropdownMenu.Item key={c.id} className={menuItem} onSelect={() => choose(c.id)}>
      <span className="truncate">
        {c.title} · {c.artist} · {Math.floor(c.durationSec / 60)}:{String(c.durationSec % 60).padStart(2, "0")}
        {c.words ? ` · ${t("lyrics.words")}` : c.synced ? ` · ${t("lyrics.synced")}` : ""}
        {c.credit ? ` · YouTube Music (${c.credit})` : ""}
      </span>
    </DropdownMenu.Item>
  ));
}

/** A line whose words light up as they are sung. The position comes a few times a second, so
 *  the words due before the next one are timed from here. */
function Words({ words, offsetMs }: { words: NonNullable<LyricLine["words"]>; offsetMs: number }) {
  const position = useProgress((s) => s.positionSec * 1000);
  const playing = usePlayer((s) => s.status === "playing");
  const [sung, setSung] = useState(-1);
  useEffect(() => {
    setSung(activeLine(words, position, offsetMs));
    if (!playing) return;
    const timers = words.flatMap((word, i) => {
      const wait = word.timeMs + offsetMs - position;
      return wait > 0 && wait < 1000 ? [setTimeout(() => setSung(i), wait)] : [];
    });
    return () => timers.forEach(clearTimeout);
  }, [words, offsetMs, position, playing]);
  return words.map((word, i) => (
    <span key={i} className={i <= sung ? "text-accent" : ""}>
      {word.text}
    </span>
  ));
}

/** Has the times of the song fitted to this music video, while its lyrics are open and it plays.
 *  Says how that is going, or `null` when there is nothing to do. */
function useFitting(track: Track, lyrics: Lyrics | undefined): "fitting" | "unheard" | null {
  const client = useQueryClient();
  const off = useSettings((s) => s.lyricsFitOff);
  const playing = usePlayer((s) => s.status === "playing");
  // The Track that was heard here: a pause does not end the work.
  const [heard, setHeard] = useState<string | null>(null);
  useEffect(() => {
    if (playing) setHeard(track.videoId);
  }, [playing, track.videoId]);
  const [unheard, setUnheard] = useState<string | null>(null);
  const wanted = !off && !!lyrics?.fits && heard === track.videoId;
  const latest = useRef(track);
  latest.current = track;
  useEffect(() => {
    if (!wanted) return;
    const { videoId } = latest.current;
    let left = false;
    setUnheard(null);
    void api.fitLyrics(latest.current).then(
      (result) => {
        if (left) return;
        if (result === "unheard") setUnheard(videoId);
        else void client.invalidateQueries({ queryKey: ["lyrics", videoId] });
      },
      () => {}, // The words are there without times; the next visit tries again.
    );
    return () => {
      left = true;
      void api.stopFittingLyrics(videoId).catch(() => {});
    };
  }, [wanted, track.videoId, client]);
  if (!wanted) return null;
  return unheard === track.videoId ? "unheard" : "fitting";
}

/** How large the lines are: beside the cover, alone on the screen, and in the Mini player. */
const SIZES = {
  panel: "text-[clamp(22px,2.6vw,38px)] pr-[12%] py-[28vh]",
  karaoke: "text-[clamp(24px,3vw,42px)] text-center px-[6%] py-[36vh]",
  mini: "text-[18px] pr-2 py-[120px]",
} as const;

/** Re-renders only when the sung line changes, not every tick. */
function Synced({ lyrics, latin, size }: { lyrics: Lyrics; /** Each line in Latin letters, when asked for. */ latin?: (string | null)[]; size: keyof typeof SIZES }) {
  const active = useProgress((s) => activeLine(lyrics.lines, s.positionSec * 1000, lyrics.offsetMs));
  const list = useRef<HTMLOListElement>(null);
  const karaoke = size === "karaoke";
  const shown = useRef(false);
  useEffect(() => {
    const calm = window.matchMedia("(prefers-reduced-motion: reduce)").matches;
    list.current?.children[Math.max(active, 0)]?.scrollIntoView({
      block: "center",
      // It opens where the song is, without rolling through the lines before.
      behavior: calm || !shown.current ? "auto" : "smooth",
    });
    shown.current = true;
  }, [active, size]);

  return (
    <ol ref={list} className={`appear font-display leading-[1.18] font-extrabold tracking-[-0.03em] ${SIZES[size]}`}>
      {lyrics.lines.map((line, i) => (
        <li key={i} className={karaoke ? "py-3" : ""}>
          <button
            type="button"
            aria-current={i === active ? "true" : undefined}
            className={`rounded-surface py-2 transition-transform duration-200 hover:text-fg-primary ${
              // Room for the active line, which is drawn 1.12 times as large.
              karaoke ? "w-full text-center" : line.voice === "second" ? "ml-[11%] w-[89%] origin-right text-right" : "w-[89%] origin-left text-left"
            } ${line.voice === "background" ? "text-[0.7em]" : ""} ${
              i !== active ? "text-fg-secondary" : karaoke ? "text-[2em] leading-[1.05] text-fg-primary" : "scale-[1.12] text-fg-primary"
            }`}
            onClick={() => usePlayer.getState().seek(Math.max(line.timeMs + lyrics.offsetMs, 0) / 1000)}
          >
            {i === active && line.words?.length ? <Words words={line.words} offsetMs={lyrics.offsetMs} /> : line.text || "♪"}
            {latin?.[i] && <span className="mt-1 block text-[0.55em] font-semibold tracking-normal">{latin[i]}</span>}
          </button>
        </li>
      ))}
    </ol>
  );
}

export function LyricsPanel({
  track,
  karaoke = false,
  onKaraoke,
  compact,
}: {
  track: Track;
  karaoke?: boolean;
  onKaraoke?: (on: boolean) => void;
  /** Words only, for the Mini player. */
  compact?: boolean;
}) {
  const { t } = useTranslation();
  const client = useQueryClient();
  const fail = useFail();
  const key = ["lyrics", track.videoId];
  const lyrics = useQuery({
    queryKey: key,
    queryFn: () => api.lyrics(track),
    retry: 1,
    staleTime: Infinity,
  });
  const file = useRef<HTMLInputElement>(null);
  const [open, setOpen] = useState<"timing" | "publish" | "share" | null>(null);
  const [first, setFirst] = useState(0);
  /** The Track whose lines were timed here: only those are offered to LRCLIB, not its own back to it. */
  const [mine, setMine] = useState<string | null>(null);
  const change = useMutation({
    mutationFn: (write: () => Promise<void>) => write(),
    onSuccess: () => client.invalidateQueries({ queryKey: key }),
    onError: fail,
  });

  const load = async (chosen: File | undefined) => {
    if (!chosen) return;
    try {
      await api.importLyrics(track.videoId, await chosen.text());
      await client.invalidateQueries({ queryKey: key });
    } catch {
      toast(t("lyrics.badFile"), "error");
    }
  };

  const data = lyrics.data;
  const fitting = useFitting(track, data);
  const synced = data?.status === "synced";
  const lines = synced ? data.lines.map((x) => x.text) : data?.status === "plain" ? (data.plain ?? "").split("\n") : [];
  const foreign = lines.some((line) => OTHER_SCRIPT.test(line));
  const romanize = useSettings((s) => s.romanizeLyrics);
  const latin = useQuery({
    queryKey: ["romanized", track.videoId, lines],
    queryFn: () => api.romanize(lines),
    enabled: foreign && romanize,
    staleTime: Infinity,
  }).data;
  const shownLatin = romanize ? latin : undefined;
  const written = lines.filter((line) => line.trim());

  const share = () => {
    // The line being sung is chosen already.
    const now = synced ? activeLine(data.lines, useProgress.getState().positionSec * 1000, data.offsetMs) : 0;
    setFirst(Math.max(lines.slice(0, now + 1).filter((line) => line.trim()).length - 1, 0));
    setOpen("share");
  };

  return (
    <section aria-label={t("lyrics.title")} className="flex min-h-0 w-full flex-1 flex-col">
      <PublishDialog track={track} open={open === "publish"} onClose={() => setOpen(null)} />
      {written.length > 0 && <ShareDialog track={track} lines={written} first={first} open={open === "share"} onClose={() => setOpen(null)} />}
      {open === "timing" && (
        <LyricsTiming
          track={track}
          words={lines.join("\n")}
          times={synced ? data.lines.map((l) => l.timeMs + data.offsetMs) : []}
          saved={() => setMine(track.videoId)}
          done={() => setOpen(null)}
        />
      )}
      <div
        data-scroll
        className="flex min-h-0 flex-1 flex-col overflow-y-auto [mask-image:linear-gradient(transparent,#000_9%,#000_91%,transparent)] [scrollbar-width:none]"
        inert={open === "timing"}
      >
        <div className="my-auto">
          {lyrics.isPending && <p className="text-fg-secondary">{t("lyrics.loading")}</p>}
          {lyrics.isError && (
            <div role="alert" className="flex flex-col items-start gap-4">
              <p>{t(`error.${toApiError(lyrics.error).code}`)}</p>
              <button type="button" className={smallButton} onClick={() => void lyrics.refetch()}>
                {t("state.retry")}
              </button>
            </div>
          )}
          {(data?.status === "none" || data?.status === "instrumental" || data?.status === "disabled") && (
            <p className={`text-fg-secondary ${compact ? "" : "font-display text-[19px] font-bold"}`}>{t(`lyrics.${data.status}`)}</p>
          )}
          {data?.status === "plain" && !!(data.otherSec || fitting) && (
            <p className={`text-fg-secondary ${compact ? "text-[12px]" : "text-[14px]"}`}>
              {data.otherSec ? `${t("lyrics.elsewhere", { time: formatTime(data.otherSec) })} ` : ""}
              {t(`lyrics.${fitting ?? "unfit"}`)}
            </p>
          )}
          {data?.status === "plain" && (
            <p className={`py-12 leading-relaxed font-semibold whitespace-pre-line select-text ${compact ? "text-[14px]" : "text-[18px]"}`}>
              {shownLatin ? lines.map((line, i) => (shownLatin[i] ? `${line}\n${shownLatin[i]}` : line)).join("\n") : data.plain}
            </p>
          )}
          {synced && <Synced lyrics={data} latin={shownLatin} size={compact ? "mini" : karaoke ? "karaoke" : "panel"} />}
          {written.length > 0 && data?.credit && (
            <p className={`pb-8 text-[12px] text-fg-secondary ${karaoke ? "text-center" : ""}`}>{t("lyrics.credit", { name: data.credit })}</p>
          )}
        </div>
      </div>

      {karaoke && foreign && (
        <div className="absolute top-6 right-20">
          <RomanizeChip />
        </div>
      )}
      {!compact && !karaoke && (
        <div className="flex flex-wrap items-center gap-2 pt-5" inert={open === "timing"}>
          {data?.status === "disabled" ? (
            <button type="button" className={chip} onClick={() => change.mutate(() => api.setLyricsDisabled(track.videoId, false))}>
              {t("lyrics.enable")}
            </button>
          ) : (
            <>
              {synced && (
                <button type="button" className={chip} onClick={() => onKaraoke?.(true)}>
                  <KaraokeIcon aria-hidden className="size-4" />
                  {t("lyrics.karaoke")}
                </button>
              )}
              {written.length > 0 && (
                <button type="button" className={chip} onClick={share}>
                  <ShareIcon aria-hidden className="size-4" />
                  {t("lyrics.share")}
                </button>
              )}
              {foreign && <RomanizeChip />}
              <DropdownMenu.Root>
                <DropdownMenu.Trigger className={chip}>
                  <SwapIcon aria-hidden className="size-4" />
                  {t("lyrics.wrong")}
                </DropdownMenu.Trigger>
                <DropdownMenu.Portal>
                  <DropdownMenu.Content collisionPadding={menuPadding} className={`${menuContent} max-w-md`}>
                    <DropdownMenu.Label className={`px-3 pt-2 pb-1.5 ${caps}`}>{t("lyrics.other")}</DropdownMenu.Label>
                    <Candidates track={track} choose={(id) => change.mutate(() => api.chooseLyrics(track.videoId, id))} />
                    <DropdownMenu.Separator className={menuLine} />
                    <DropdownMenu.Item className={menuItem} onSelect={() => setOpen("timing")}>
                      <ClockIcon aria-hidden className="size-[18px] text-fg-secondary" />
                      {t("timing.open")}
                    </DropdownMenu.Item>
                    <DropdownMenu.Item className={menuItem} onSelect={() => file.current?.click()}>
                      <FolderIcon aria-hidden className="size-[18px] text-fg-secondary" />
                      {t("lyrics.import")}
                    </DropdownMenu.Item>
                    <DropdownMenu.Item className={menuItem} onSelect={() => change.mutate(() => api.setLyricsDisabled(track.videoId, true))}>
                      <CloseIcon aria-hidden className="size-[18px] text-fg-secondary" />
                      {t("lyrics.disable")}
                    </DropdownMenu.Item>
                  </DropdownMenu.Content>
                </DropdownMenu.Portal>
              </DropdownMenu.Root>
              {synced && (
                <div role="group" aria-label={t("lyrics.offset", { value: seconds(data.offsetMs) })} className="flex h-[38px] items-center rounded-control border border-hairline-control px-0.5">
                  <IconButton
                    label={t("lyrics.earlier")}
                    className="!size-8"
                    onClick={() => change.mutate(() => api.setLyricsOffset(track.videoId, data.offsetMs - STEP_MS))}
                  >
                    <MinusIcon className="size-4" />
                  </IconButton>
                  <span className="min-w-12 text-center font-mono text-[12px]">{seconds(data.offsetMs)}s</span>
                  <IconButton
                    label={t("lyrics.later")}
                    className="!size-8"
                    onClick={() => change.mutate(() => api.setLyricsOffset(track.videoId, data.offsetMs + STEP_MS))}
                  >
                    <PlusIcon className="size-4" />
                  </IconButton>
                </div>
              )}
              {synced && mine === track.videoId && (
                <button type="button" className={chip} onClick={() => setOpen("publish")}>
                  <ShareIcon aria-hidden className="size-4" />
                  {t("timing.publish")}
                </button>
              )}
              <input
                ref={file}
                type="file"
                accept=".lrc,text/plain"
                aria-label={t("lyrics.import")}
                className="hidden"
                onChange={(e) => {
                  void load(e.target.files?.[0]);
                  e.target.value = "";
                }}
              />
            </>
          )}
        </div>
      )}
    </section>
  );
}
