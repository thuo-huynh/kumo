import { isTauri } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { useQuery, useQueryClient } from "@tanstack/react-query";
import { Dialog } from "radix-ui";
import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { create } from "zustand";
import { toApiError, type Track } from "../lib/api";
import { dataApi } from "../lib/data";
import { asBefore, keyName, smartOrder, type Tone } from "../lib/reorder";
import { toast } from "../stores/ui";
import { dialogContent, dialogOverlay, primaryButton, secondaryButton } from "./ui";

/** The order each list had before Smart reorder, until restored or Kumo is closed. */
const useBefore = create<Record<string, Track[] | undefined>>(() => ({}));

function Preview({ tracks, apply }: { tracks: Track[]; apply: (ordered: Track[]) => void }) {
  const { t } = useTranslation();
  const client = useQueryClient();
  const ids = tracks.map((x) => x.videoId);
  const tones = useQuery({ queryKey: ["tones", ids], queryFn: () => dataApi.tones(ids), staleTime: 0 });
  const [progress, setProgress] = useState<{ done: number; total: number } | null>(null);
  const running = progress !== null && progress.done < progress.total;

  useEffect(() => {
    if (!isTauri()) return;
    const off = listen<{ done: number; total: number }>("analysis", ({ payload }) => {
      setProgress(payload);
      void client.invalidateQueries({ queryKey: ["tones"] });
    });
    // Closing the preview stops the work it started.
    return () => {
      void off.then((stop) => stop());
      void dataApi.stopAnalysis().catch(() => {});
    };
  }, [client]);

  if (tones.isError) return <p role="alert">{t(`error.${toApiError(tones.error).code}`)}</p>;
  if (!tones.data) return <p className="mt-3 text-fg-secondary">{t("reorder.loading")}</p>;
  const known = new Map<string, Tone>(tones.data.map((x) => [x.videoId, x]));
  const ordered = smartOrder(tracks, tones.data);
  const unknown = tracks.filter((x) => !known.has(x.videoId)).map((x) => x.videoId);

  const analyse = () => {
    setProgress({ done: 0, total: unknown.length });
    dataApi.runAnalysis(unknown).catch((error) => {
      setProgress(null);
      toast(t(`error.${toApiError(error).code}`), "error");
    });
  };
  const stop = () => {
    setProgress(null);
    void dataApi.stopAnalysis().catch(() => {});
  };

  return (
    <>
      {unknown.length > 0 && (
        <div className="mt-3 flex items-center gap-3 text-[13px] text-fg-secondary">
          <span className="flex-1">
            {running
              ? t("reorder.analysing", { done: progress.done, total: progress.total })
              : t("reorder.unknown", { count: unknown.length })}
          </span>
          <button type="button" className={secondaryButton} onClick={running ? stop : analyse}>
            {t(running ? "reorder.stop" : "reorder.analyse")}
          </button>
        </div>
      )}
      <ol aria-label={t("reorder.preview")} className="mt-3 max-h-[50vh] overflow-y-auto">
        {ordered.map((track) => {
          const tone = known.get(track.videoId);
          return (
            <li key={track.videoId} className="flex h-8 items-center gap-3">
              <span className="min-w-0 flex-1 truncate">{track.title}</span>
              <span className="font-mono text-[11px] text-fg-secondary">
                {[tone?.bpm != null && `${Math.round(tone.bpm)} BPM`, tone?.key != null && keyName(tone.key)]
                  .filter(Boolean)
                  .join(" · ") || "—"}
              </span>
            </li>
          );
        })}
      </ol>
      <div className="mt-4 flex justify-end gap-2">
        <Dialog.Close className={secondaryButton}>{t("library.cancel")}</Dialog.Close>
        <button type="button" className={primaryButton} disabled={running} onClick={() => apply(ordered)}>
          {t("reorder.apply")}
        </button>
      </div>
    </>
  );
}

/**
 * Previews a smoother order of `tracks` and hands it to `reorder`; `list` names the
 * list, so its order from before can be brought back.
 */
export function SmartReorder({
  list,
  tracks,
  reorder,
}: {
  list: string;
  tracks: Track[];
  reorder: (ordered: Track[]) => void;
}) {
  const { t } = useTranslation();
  const [open, setOpen] = useState(false);
  const before = useBefore((s) => s[list]);
  return (
    <div className="flex gap-2">
      <button type="button" className={secondaryButton} disabled={tracks.length < 3} onClick={() => setOpen(true)}>
        {t("reorder.title")}
      </button>
      {before && (
        <button
          type="button"
          className={secondaryButton}
          onClick={() => {
            reorder(asBefore(tracks, before));
            useBefore.setState({ [list]: undefined });
          }}
        >
          {t("reorder.undo")}
        </button>
      )}
      <Dialog.Root open={open} onOpenChange={setOpen}>
        <Dialog.Portal>
          <Dialog.Overlay className={dialogOverlay} />
          <Dialog.Content className={`${dialogContent} w-[30rem]`} aria-describedby={undefined}>
            <Dialog.Title className="font-display text-[18px] font-bold">{t("reorder.title")}</Dialog.Title>
            <Preview
              tracks={tracks}
              apply={(ordered) => {
                // The first order is the one to go back to, however often this is used.
                useBefore.setState({ [list]: before ?? tracks });
                reorder(ordered);
                setOpen(false);
              }}
            />
          </Dialog.Content>
        </Dialog.Portal>
      </Dialog.Root>
    </div>
  );
}
