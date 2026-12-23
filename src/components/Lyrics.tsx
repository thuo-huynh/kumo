import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { DropdownMenu } from "radix-ui";
import { useEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { api, toApiError, type LyricLine, type Lyrics, type Track } from "../lib/api";
import { activeLine } from "../lib/lyrics";
import { LyricsTiming, PublishDialog } from "./LyricsTiming";
import { shareCard } from "../lib/shareCard";
import { usePlayer, useProgress } from "../player/store";
import { updateSettings, useSettings } from "../stores/settings";
import { toast } from "../stores/ui";
import { menuContent, menuItem, primaryButton, secondaryButton } from "./ui";

const STEP_MS = 500;
const SHARE_MAX = 5;
/** Kana, Hangul and Cyrillic; kanji alone are not offered, as they may be Chinese. */
const OTHER_SCRIPT = /[\u3041-\u30ff\uac00-\ud7a3\u0400-\u04ff]/;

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
    <span key={i} className={i <= sung ? "text-accent" : "text-fg-secondary"}>
      {word.text}
    </span>
  ));
}

/** Re-renders only when the sung line changes, not every tick. */
function Synced({
  lyrics,
  latin,
  karaoke,
  picked,
  onPick,
}: {
  lyrics: Lyrics;
  /** Each line in Latin letters, when asked for. */
  latin?: (string | null)[];
  karaoke: boolean;
  picked: number[] | null;
  onPick: (index: number) => void;
}) {
  const active = useProgress((s) => activeLine(lyrics.lines, s.positionSec * 1000, lyrics.offsetMs));
  const list = useRef<HTMLOListElement>(null);
  useEffect(() => {
    if (picked) return;
    const calm = window.matchMedia("(prefers-reduced-motion: reduce)").matches;
    list.current?.children[Math.max(active, 0)]?.scrollIntoView({
      block: "center",
      behavior: calm ? "auto" : "smooth",
    });
  }, [active, karaoke, picked]);

  return (
    <ol
      ref={list}
      className={`py-[20vh] ${karaoke ? "text-center text-[40px]" : "text-[22px]"} leading-snug font-bold`}
    >
      {lyrics.lines.map((line, i) => (
        <li key={i}>
          <button
            type="button"
            aria-current={i === active ? "true" : undefined}
            aria-pressed={picked ? picked.includes(i) : undefined}
            className={`w-full rounded-control px-3 py-1.5 hover:bg-overlay-hover ${
              line.voice === "second" ? "text-right" : karaoke ? "text-center" : "text-left"
            } ${line.voice === "background" ? "text-[0.7em]" : ""} ${
              picked?.includes(i) ? "bg-overlay-selected" : ""
            } ${i === active ? "text-accent" : "text-fg-secondary"}`}
            onClick={() =>
              picked ? onPick(i) : usePlayer.getState().seek(Math.max(line.timeMs + lyrics.offsetMs, 0) / 1000)
            }
          >
            {i === active && line.words?.length ? (
              <Words words={line.words} offsetMs={lyrics.offsetMs} />
            ) : (
              line.text || "♪"
            )}
            {latin?.[i] && <span className="block text-[0.7em] font-normal opacity-80">{latin[i]}</span>}
          </button>
        </li>
      ))}
    </ol>
  );
}

export function LyricsPanel({
  track,
  karaoke,
  onKaraoke,
  compact,
}: {
  track: Track;
  karaoke: boolean;
  onKaraoke: (on: boolean) => void;
  /** Words only, for the Mini player. */
  compact?: boolean;
}) {
  const { t } = useTranslation();
  const client = useQueryClient();
  const key = ["lyrics", track.videoId];
  const lyrics = useQuery({
    queryKey: key,
    queryFn: () => api.lyrics(track),
    retry: 1,
    staleTime: Infinity,
  });
  const [picked, setPicked] = useState<number[] | null>(null);
  const file = useRef<HTMLInputElement>(null);
  const [timing, setTiming] = useState(false);
  const [publishing, setPublishing] = useState(false);
  /** The Track whose lines were timed here: only those are offered to LRCLIB, not its own back to it. */
  const [mine, setMine] = useState<string | null>(null);
  const change = useMutation({
    mutationFn: (write: () => Promise<void>) => write(),
    onSuccess: () => client.invalidateQueries({ queryKey: key }),
    onError: (error) => toast(t(`error.${toApiError(error).code}`), "error"),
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

  const pick = (i: number) =>
    setPicked((now) => {
      if (!now) return now;
      if (now.includes(i)) return now.filter((x) => x !== i);
      return now.length < SHARE_MAX ? [...now, i] : now;
    });

  const save = async () => {
    if (!data || !picked?.length) return;
    try {
      const lines = [...picked].sort((a, b) => a - b).map((i) => data.lines[i].text);
      const path = await api.saveShareCard(await shareCard(track, lines));
      toast(t("lyrics.saved", { path }));
      setPicked(null);
    } catch (error) {
      toast(t(`error.${toApiError(error).code}`), "error");
    }
  };

  return (
    <section aria-label={t("lyrics.title")} className="flex min-h-0 w-full max-w-2xl flex-col">
      <PublishDialog track={track} open={publishing} onClose={() => setPublishing(false)} />
      <div data-scroll className="min-h-0 flex-1 overflow-y-auto">
        {timing && (
          <LyricsTiming
            track={track}
            words={lines.join("\n")}
            times={synced ? data.lines.map((l) => l.timeMs + data.offsetMs) : []}
            saved={() => setMine(track.videoId)}
            done={() => setTiming(false)}
          />
        )}
        {!timing && (
          <>
            {lyrics.isPending && <p className="text-fg-secondary">{t("lyrics.loading")}</p>}
            {lyrics.isError && (
              <div role="alert">
                <p>{t(`error.${toApiError(lyrics.error).code}`)}</p>
                <button type="button" className={`mt-2 ${secondaryButton}`} onClick={() => void lyrics.refetch()}>
                  {t("state.retry")}
                </button>
              </div>
            )}
            {(data?.status === "none" || data?.status === "instrumental" || data?.status === "disabled") && (
              <p className="text-fg-secondary">{t(`lyrics.${data.status}`)}</p>
            )}
            {data?.status === "plain" && (
              <p className="text-[18px] leading-relaxed whitespace-pre-line">
                {shownLatin
                  ? lines.map((line, i) => (shownLatin[i] ? `${line}\n${shownLatin[i]}` : line)).join("\n")
                  : data.plain}
              </p>
            )}
            {synced && <Synced lyrics={data} latin={shownLatin} karaoke={karaoke} picked={picked} onPick={pick} />}
          </>
        )}
      </div>

      <div className={compact || timing ? "hidden" : "flex flex-wrap items-center justify-center gap-2 pt-3"}>
        {picked ? (
          <>
            <span className="text-[13px] text-fg-secondary">{t("lyrics.pick", { max: SHARE_MAX })}</span>
            <button type="button" className={primaryButton} disabled={!picked.length} onClick={() => void save()}>
              {t("lyrics.saveImage")}
            </button>
            <button type="button" className={secondaryButton} onClick={() => setPicked(null)}>
              {t("library.cancel")}
            </button>
          </>
        ) : data?.status === "disabled" ? (
          <button
            type="button"
            className={secondaryButton}
            onClick={() => change.mutate(() => api.setLyricsDisabled(track.videoId, false))}
          >
            {t("lyrics.enable")}
          </button>
        ) : (
          <>
            {synced && (
              <>
                <button
                  type="button"
                  aria-label={t("lyrics.earlier")}
                  className={secondaryButton}
                  onClick={() => change.mutate(() => api.setLyricsOffset(track.videoId, data.offsetMs - STEP_MS))}
                >
                  −0.5s
                </button>
                <span className="font-mono text-[12px] text-fg-secondary">
                  {t("lyrics.offset", {
                    value: (data.offsetMs / 1000).toFixed(1),
                  })}
                </span>
                <button
                  type="button"
                  aria-label={t("lyrics.later")}
                  className={secondaryButton}
                  onClick={() => change.mutate(() => api.setLyricsOffset(track.videoId, data.offsetMs + STEP_MS))}
                >
                  +0.5s
                </button>
                <button
                  type="button"
                  aria-pressed={karaoke}
                  className={secondaryButton}
                  onClick={() => onKaraoke(!karaoke)}
                >
                  {t("lyrics.karaoke")}
                </button>
                <button type="button" className={secondaryButton} onClick={() => setPicked([])}>
                  {t("lyrics.share")}
                </button>
              </>
            )}
            {foreign && (
              <button
                type="button"
                aria-pressed={romanize}
                className={secondaryButton}
                onClick={() => void updateSettings({ romanizeLyrics: !romanize })}
              >
                {t("lyrics.romanize")}
              </button>
            )}
            <DropdownMenu.Root>
              <DropdownMenu.Trigger className={secondaryButton}>{t("lyrics.choose")}</DropdownMenu.Trigger>
              <DropdownMenu.Portal>
                <DropdownMenu.Content className={`${menuContent} max-h-72 max-w-md overflow-y-auto`}>
                  <Candidates track={track} choose={(id) => change.mutate(() => api.chooseLyrics(track.videoId, id))} />
                </DropdownMenu.Content>
              </DropdownMenu.Portal>
            </DropdownMenu.Root>
            <button
              type="button"
              className={secondaryButton}
              onClick={() => {
                onKaraoke(false);
                setTiming(true);
              }}
            >
              {t("timing.open")}
            </button>
            {synced && mine === track.videoId && (
              <button type="button" className={secondaryButton} onClick={() => setPublishing(true)}>
                {t("timing.publish")}
              </button>
            )}
            <button type="button" className={secondaryButton} onClick={() => file.current?.click()}>
              {t("lyrics.import")}
            </button>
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
            <button
              type="button"
              className={secondaryButton}
              onClick={() => change.mutate(() => api.setLyricsDisabled(track.videoId, true))}
            >
              {t("lyrics.disable")}
            </button>
          </>
        )}
      </div>
    </section>
  );
}
