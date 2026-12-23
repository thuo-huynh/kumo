import { useQueryClient } from "@tanstack/react-query";
import { AlertDialog } from "radix-ui";
import { useState } from "react";
import { useTranslation } from "react-i18next";
import { api, toApiError, type Track } from "../lib/api";
import { lrcTime, parseTime } from "../lib/lyrics";
import { usePlayer, useProgress } from "../player/store";
import { toast } from "../stores/ui";
import { dialogContent, dialogOverlay, primaryButton, secondaryButton } from "./ui";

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
      toast(t(`error.${toApiError(error).code}`), "error");
    }
  };

  if (!lines) {
    return (
      <div className="flex flex-col gap-2">
        <label className="text-[13px] text-fg-secondary" htmlFor="timing-words">
          {t("timing.words")}
        </label>
        <textarea
          id="timing-words"
          rows={12}
          value={text}
          onChange={(e) => setText(e.target.value)}
          className="rounded-control border border-hairline-control bg-transparent p-3 text-[14px]"
        />
        <div className="flex gap-2">
          <button type="button" className={primaryButton} disabled={!text.trim()} onClick={start}>
            {t("timing.start")}
          </button>
          <button type="button" className={secondaryButton} onClick={done}>
            {t("library.cancel")}
          </button>
        </div>
      </div>
    );
  }

  return (
    <div className="flex flex-col gap-2">
      <div className="sticky top-0 flex flex-wrap gap-2 bg-bg-elevated py-2">
        <button type="button" className={primaryButton} disabled={next >= lines.length} onClick={mark}>
          {t("timing.mark")}
        </button>
        <button type="button" className={secondaryButton} disabled={next === 0} onClick={undo}>
          {t("timing.undo")}
        </button>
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
        <button type="button" className={secondaryButton} disabled={!ready} onClick={() => void save()}>
          {t("timing.save")}
        </button>
        <button type="button" className={secondaryButton} onClick={done}>
          {t("library.cancel")}
        </button>
      </div>
      <ol className="flex flex-col gap-1">
        {lines.map((line, i) => (
          <li
            key={i}
            aria-current={i === next ? "step" : undefined}
            className={`flex items-center gap-3 rounded-control px-2 py-1 ${i === next ? "bg-overlay-selected" : ""}`}
          >
            <input
              aria-label={t("timing.time", { line: line.text })}
              value={line.time}
              placeholder="00:00.00"
              onChange={(e) => setTime(i, e.target.value)}
              className="w-24 rounded-control border border-hairline-control bg-transparent px-2 py-1 text-[13px] tabular-nums"
            />
            <span>{line.text}</span>
          </li>
        ))}
      </ol>
    </div>
  );
}

export function PublishDialog({ track, open, onClose }: { track: Track; open: boolean; onClose: () => void }) {
  const { t } = useTranslation();
  const [sending, setSending] = useState(false);
  const send = async () => {
    setSending(true);
    try {
      await api.publishLyrics(track);
      toast(t("timing.sent"));
      onClose();
    } catch (error) {
      toast(t(`error.${toApiError(error).code}`), "error");
    } finally {
      setSending(false);
    }
  };
  return (
    <AlertDialog.Root open={open} onOpenChange={(o) => !o && !sending && onClose()}>
      <AlertDialog.Portal>
        <AlertDialog.Overlay className={dialogOverlay} />
        <AlertDialog.Content className={dialogContent}>
          <AlertDialog.Title className="font-display text-[18px] font-bold">{t("timing.publish")}</AlertDialog.Title>
          <AlertDialog.Description className="mt-2 text-[13px] text-fg-secondary">
            {t("timing.confirm", { title: track.title })}
          </AlertDialog.Description>
          <div className="mt-4 flex justify-end gap-2">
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
