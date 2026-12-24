import { useQueryClient } from "@tanstack/react-query";
import { AlertDialog } from "radix-ui";
import { useEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import CloseIcon from "../assets/icons/close.svg?react";
import PlayIcon from "../assets/icons/play.svg?react";
import { returnFocus } from "../lib/focus";
import { api, type Track } from "../lib/api";
import { lrcTime, parseTime } from "../lib/lyrics";
import { useFail } from "../lib/useFail";
import { usePlayer, useProgress } from "../player/store";
import { toast } from "../stores/ui";
import { Cover } from "./Cover";
import { PlayPause, Progress } from "./PlayerBar";
import { caps, dialogContent, dialogOverlay, dialogTitle, IconButton, primaryButton, secondaryButton, Segmented } from "./ui";

type Mode = "words" | "tap" | "listen";

interface Line {
  text: string;
  /** As typed or marked; empty until then. */
  time: string;
}

/** Tap to time: play the Track and mark each line as it is sung, then fix and save. */
export function LyricsTiming({
  track,
  words,
  times,
  saved,
  done,
}: {
  track: Track;
  /** The words already shown, one line each; empty to type them. */
  words: string;
  /** Their times in milliseconds, when they are already synced. */
  times: number[];
  saved: () => void;
  done: () => void;
}) {
  const { t } = useTranslation();
  const client = useQueryClient();
  const [text, setText] = useState(words);
  const [lines, setLines] = useState<Line[] | null>(null);
  const [next, setNext] = useState(0);
  const [mode, setMode] = useState<Mode>("words");

  const fail = useFail();

  const start = () => {
    const unchanged = text === words;
    const made = text
      .split("\n")
      .map((x) => x.trim())
      .filter(Boolean);
    setLines(
      made.map((x, i) => ({
        text: x,
        time: unchanged && i < times.length ? lrcTime(times[i]) : "",
      })),
    );
    setNext(0);
  };
  const setTime = (i: number, time: string) => setLines((now) => now!.map((l, j) => (j === i ? { ...l, time } : l)));
  const mark = () => {
    setTime(next, lrcTime(useProgress.getState().positionSec * 1000));
    setNext(next + 1);
  };
  const undo = () => {
    const back = next - 1;
    const before = parseTime(lines![back - 1]?.time ?? "") ?? 0;
    usePlayer.getState().seek(before / 1000);
    setNext(back);
  };

  const parsed = lines?.map((l) => parseTime(l.time)) ?? [];
  const ready = parsed.length > 0 && parsed.every((ms, i) => ms !== null && (i === 0 || ms >= parsed[i - 1]!));

  const save = async () => {
    try {
      const lrc = lines!.map((l, i) => `[${lrcTime(parsed[i]!)}] ${l.text}`).join("\n");
      await api.importLyrics(track.videoId, lrc);
      // The times are exact now; an old nudge would move them again.
      await api.setLyricsOffset(track.videoId, 0);
      await client.invalidateQueries({ queryKey: ["lyrics", track.videoId] });
      toast(t("timing.saved"));
      saved();
      done();
    } catch (error) {
      fail(error);
    }
  };

  // Space marks a line, as long as nothing is typed or pressed with it.
  const marking = mode === "tap" && next < (lines?.length ?? 0);
  const markNow = useRef(mark);
  markNow.current = mark;
  useEffect(() => {
    if (!marking) return;
    const onKey = (e: KeyboardEvent) => {
      if (e.key !== " " || (e.target as Element).closest?.("input, textarea, button, [role=slider]")) return;
      e.preventDefault();
      e.stopPropagation();
      markNow.current();
    };
    window.addEventListener("keydown", onKey, true);
    return () => window.removeEventListener("keydown", onKey, true);
  }, [marking]);
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.key !== "Escape" || e.defaultPrevented) return;
      // Now Playing, underneath, leaves this Escape alone.
      e.preventDefault();
      done();
    };
    window.addEventListener("keydown", onKey, true);
    return () => window.removeEventListener("keydown", onKey, true);
  }, [done]);
  const row = useRef<HTMLLIElement>(null);
  const heard = useProgress((s) => {
    if (mode !== "listen") return -1;
    return parsed.findLastIndex((ms) => ms !== null && ms <= s.positionSec * 1000);
  });
  const at = mode === "listen" ? heard : next;
  useEffect(() => void row.current?.scrollIntoView({ block: "center" }), [at]);

  const change = (to: Mode) => {
    if (to === "words") setLines(null);
    else if (!lines) start();
    if (to === "listen") usePlayer.getState().seek(Math.max((parsed[0] ?? 0) / 1000 - 2, 0));
    setMode(to);
  };

  return (
    <div role="group" aria-label={t("timing.title")} className="absolute inset-0 z-10 flex flex-col bg-bg-base">
      <header className="flex items-center gap-4 border-b border-hairline-subtle px-7 py-4">
        <Cover url={track.thumbnailUrl} size={52} alt="" />
        <div className="min-w-0 flex-1">
          <h2 className="truncate font-display text-[18px] leading-tight font-bold tracking-[-0.02em]">{t("timing.title")}</h2>
          <p className="truncate text-[13px] text-fg-secondary">{[track.title, ...track.artists].join(", ")}</p>
        </div>
        <Segmented
          label={t("timing.modes")}
          value={mode}
          options={[
            ["words", t("timing.type")],
            ["tap", t("timing.tap")],
            ...(ready ? [["listen", t("timing.listen")] as const] : []),
          ]}
          onChange={change}
          disabled={!text.trim()}
        />
        <IconButton label={t("library.close")} onClick={done}>
          <CloseIcon className="size-[18px]" />
        </IconButton>
      </header>

      <div data-scroll className="min-h-0 flex-1 overflow-y-auto px-7 py-8">
        <div className="mx-auto max-w-[1100px]">
          {!lines ? (
            <div className="flex flex-col items-start gap-3">
              <label className={caps} htmlFor="timing-words">
                {t("timing.words")}
              </label>
              <textarea
                id="timing-words"
                rows={12}
                value={text}
                onChange={(e) => setText(e.target.value)}
                className="w-full rounded-panel border border-hairline-control bg-transparent p-5 text-[15px] leading-relaxed select-text"
              />
              <button type="button" className={primaryButton} disabled={!text.trim()} onClick={() => change("tap")}>
                {t("timing.start")}
              </button>
            </div>
          ) : (
            <ol className="border-t border-hairline-subtle">
              {lines.map((line, i) => (
                <li
                  key={i}
                  ref={i === at ? row : undefined}
                  aria-current={i === at ? "step" : undefined}
                  className={`flex items-center gap-5 border-b border-hairline-subtle px-4 py-2.5 ${
                    i === at ? "bg-accent-tint shadow-[inset_3px_0_0_var(--k-accent-base)]" : ""
                  }`}
                >
                  <input
                    aria-label={t("timing.time", { line: line.text })}
                    value={line.time}
                    placeholder="--:--.--"
                    onChange={(e) => setTime(i, e.target.value)}
                    className="h-9 w-28 shrink-0 rounded-surface border border-transparent bg-transparent px-2 font-mono text-[13px] text-accent placeholder:text-fg-secondary hover:border-hairline-control focus:border-hairline-control"
                  />
                  <span
                    className={`min-w-0 flex-1 font-display font-bold tracking-[-0.02em] ${
                      i === at ? "text-[26px] leading-tight" : `text-[18px] ${i > at ? "text-fg-secondary" : ""}`
                    }`}
                  >
                    {line.text}
                  </span>
                  {i === at && mode === "tap" ? (
                    <kbd aria-hidden className="rounded-surface border border-hairline-control px-2 py-1 font-mono text-[11px]">
                      {t("timing.space")}
                    </kbd>
                  ) : (
                    parsed[i] !== null && (
                      <IconButton label={t("timing.from", { line: line.text })} onClick={() => usePlayer.getState().seek(parsed[i]! / 1000)}>
                        <PlayIcon className="size-4" />
                      </IconButton>
                    )
                  )}
                </li>
              ))}
            </ol>
          )}
        </div>
      </div>

      <footer className="flex flex-wrap items-center gap-3 border-t border-hairline-subtle px-7 py-4">
        <PlayPause />
        <div className="min-w-64 flex-1">
          <Progress />
        </div>
        {lines && (
          <>
            {mode === "tap" && (
              <>
                <button
                  type="button"
                  className={secondaryButton}
                  onClick={() => {
                    usePlayer.getState().seek(0);
                    setNext(0);
                  }}
                >
                  {t("timing.restart")}
                </button>
                <button type="button" className={secondaryButton} disabled={next === 0} onClick={undo}>
                  {t("timing.undo")}
                </button>
                <button type="button" className={secondaryButton} disabled={next >= lines.length} onClick={mark}>
                  {t("timing.mark")}
                </button>
              </>
            )}
            <button
              type="button"
              className={primaryButton}
              disabled={!ready}
              title={ready ? undefined : t("timing.notReady")}
              onClick={() => void save()}
            >
              {t("timing.save")}
            </button>
          </>
        )}
      </footer>
    </div>
  );
}

export function PublishDialog({ track, open, onClose }: { track: Track; open: boolean; onClose: () => void }) {
  const { t } = useTranslation();
  const fail = useFail();
  const [sending, setSending] = useState(false);
  const send = async () => {
    setSending(true);
    try {
      await api.publishLyrics(track);
      toast(t("timing.sent"));
      onClose();
    } catch (error) {
      fail(error);
    } finally {
      setSending(false);
    }
  };
  return (
    <AlertDialog.Root open={open} onOpenChange={(o) => !o && !sending && onClose()}>
      <AlertDialog.Portal>
        <AlertDialog.Overlay className={dialogOverlay} />
        <AlertDialog.Content className={dialogContent} onCloseAutoFocus={returnFocus}>
          <AlertDialog.Title className={dialogTitle}>{t("timing.publish")}</AlertDialog.Title>
          <AlertDialog.Description className="mt-2 text-fg-secondary">
            {t("timing.confirm", { title: track.title })}
          </AlertDialog.Description>
          <div className="mt-6 flex justify-end gap-2.5">
            <AlertDialog.Cancel className={secondaryButton} disabled={sending}>
              {t("library.cancel")}
            </AlertDialog.Cancel>
            <button type="button" className={primaryButton} disabled={sending} onClick={() => void send()}>
              {sending ? t("timing.sending") : t("timing.send")}
            </button>
          </div>
        </AlertDialog.Content>
      </AlertDialog.Portal>
    </AlertDialog.Root>
  );
}
