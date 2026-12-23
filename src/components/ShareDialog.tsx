import { useQuery } from "@tanstack/react-query";
import { useEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import CheckIcon from "../assets/icons/check.svg?react";
import DownloadIcon from "../assets/icons/download.svg?react";
import { api, type Track } from "../lib/api";
import { blend } from "../lib/color";
import { BACKGROUNDS, cardCover, drawCard, png, pngBlob, SHAPES, type Background, type Shape } from "../lib/shareCard";
import { washShare } from "../lib/theme";
import { useCoverColor } from "../lib/useCoverColor";
import { useFail } from "../lib/useFail";
import { useActiveTheme } from "../stores/settings";
import { toast } from "../stores/ui";
import { caps, chip, Modal, primaryButton, secondaryButton, Segmented } from "./ui";

const MAX = 4;

function Card({ track, lines, first }: { track: Track; lines: string[]; first: number }) {
  const { t } = useTranslation();
  const fail = useFail();
  const [picked, setPicked] = useState([first]);
  const [background, setBackground] = useState<Background>("cover");
  const [shape, setShape] = useState<Shape>("tall");
  const canvas = useRef<HTMLCanvasElement>(null);
  const list = useRef<HTMLUListElement>(null);
  const cover = useQuery({ queryKey: ["card-cover", track.thumbnailUrl], queryFn: () => cardCover(track), staleTime: Infinity }).data;
  const color = useCoverColor(track.thumbnailUrl);
  const { base, keys } = useActiveTheme();
  const wash = color && blend(color, washShare(color, { base, keys }, "off"), keys.background);

  useEffect(() => {
    if (!canvas.current) return;
    const chosen = picked.toSorted((a, b) => a - b).map((i) => lines[i]);
    const colors = { background: keys.background, text: keys.text, accent: keys.accent, glow: keys.glow1 };
    drawCard(canvas.current, track, chosen, cover ?? null, { background, shape, colors, wash });
  }, [track, lines, picked, cover, background, shape, keys, wash]);
  // Opens at the line that was being sung.
  useEffect(() => void list.current?.children[first]?.scrollIntoView({ block: "center" }), [first]);

  const copy = () =>
    pngBlob(canvas.current!)
      .then((blob) => navigator.clipboard.write([new ClipboardItem({ "image/png": blob })]))
      .then(
        () => toast(t("share.copied")),
        () => toast(t("share.failed"), "error"),
      );
  const save = () =>
    png(canvas.current!)
      .then(api.saveShareCard)
      .then((path) => toast(t("lyrics.saved", { path })), fail);

  return (
    <div className="flex flex-wrap items-start gap-7">
      <div className="flex w-[300px] justify-center">
        <canvas
          ref={canvas}
          role="img"
          aria-label={t("share.preview")}
          className={`max-h-[380px] max-w-full rounded-surface ${background === "clear" ? "border border-dashed border-hairline-control" : ""}`}
          style={{ aspectRatio: SHAPES[shape].join(" / ") }}
        />
      </div>
      <div className="flex min-w-[300px] flex-1 flex-col gap-3">
        <p className={caps}>{t("share.lines", { max: MAX })}</p>
        <ul ref={list} className="relative max-h-[232px] overflow-y-auto">
          {lines.map((line, i) => {
            const on = picked.includes(i);
            return (
              <li key={i}>
                <button
                  type="button"
                  aria-pressed={on}
                  disabled={!on && picked.length >= MAX}
                  className="flex min-h-10 w-full items-center gap-3 rounded-surface px-3 py-1.5 text-left font-medium text-fg-secondary hover:bg-overlay-hover disabled:opacity-50 aria-pressed:bg-overlay-selected aria-pressed:font-semibold aria-pressed:text-fg-primary"
                  onClick={() => setPicked(on ? picked.filter((x) => x !== i) : [...picked, i])}
                >
                  <span className="min-w-0 flex-1">{line}</span>
                  {on && <CheckIcon aria-hidden className="size-4 shrink-0 text-accent" />}
                </button>
              </li>
            );
          })}
        </ul>
        <p className={`mt-1 ${caps}`}>{t("share.style")}</p>
        <div role="group" aria-label={t("share.style")} className="flex flex-wrap gap-2">
          {BACKGROUNDS.map((name) => (
            <button key={name} type="button" aria-pressed={background === name} className={chip} onClick={() => setBackground(name)}>
              {t(`share.${name}`)}
            </button>
          ))}
        </div>
        <Segmented
          label={t("share.ratio")}
          value={shape}
          options={(Object.keys(SHAPES) as Shape[]).map((name) => [name, t(`share.${name}`)] as const)}
          onChange={setShape}
        />
        <div className="mt-2 flex flex-wrap justify-end gap-2.5">
          <button type="button" className={secondaryButton} disabled={!picked.length} onClick={() => void copy()}>
            {t("share.copy")}
          </button>
          <button type="button" className={primaryButton} disabled={!picked.length} onClick={() => void save()}>
            <DownloadIcon aria-hidden className="size-[18px]" />
            {t("share.save")}
          </button>
        </div>
      </div>
    </div>
  );
}

/** Makes a picture of a few lines, to keep or to paste somewhere. */
export function ShareDialog({ track, lines, first, open, onClose }: { track: Track; lines: string[]; first: number; open: boolean; onClose: () => void }) {
  const { t } = useTranslation();
  return (
    <Modal open={open} onClose={onClose} title={t("share.title")} className="!w-[860px]">
      <Card track={track} lines={lines} first={first} />
    </Modal>
  );
}
