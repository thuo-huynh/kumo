/** Edits the tags of a local file. Nothing is written before Save. */
import { useRef, useState, type FormEvent } from "react";
import { useTranslation } from "react-i18next";
import { useQueryClient } from "@tanstack/react-query";
import { localApi, useLocal, type LocalFile } from "../lib/local";
import { toast, useUi } from "../stores/ui";
import { Cover } from "./Cover";
import { caps, input, Modal, primaryButton, secondaryButton, smallButton } from "./ui";

const FIELDS = ["title", "artists", "album", "albumArtist", "genre", "year", "trackNo", "discNo"] as const;
const NUMBERS = new Set(["year", "trackNo", "discNo"]);
const LABEL = { title: "name" } as Record<string, string>;

const close = () => useUi.setState({ taggingId: null });

function Form({ file }: { file: LocalFile }) {
  const { t } = useTranslation();
  const client = useQueryClient();
  const { info, track } = file;
  const [form, setForm] = useState(() =>
    Object.fromEntries(
      FIELDS.map((name) => [name, name === "artists" ? info.artists.join("; ") : String(info[name] ?? "")]),
    ),
  );
  const [cover, setCover] = useState<{ bytes: number[]; url: string } | "none" | null>(null);
  const [busy, setBusy] = useState(false);
  const picker = useRef<HTMLInputElement>(null);

  const choose = async (picture: File | undefined) => {
    if (!picture) return;
    const bytes = Array.from(new Uint8Array(await picture.arrayBuffer()));
    setCover({ bytes, url: URL.createObjectURL(picture) });
  };
  const text = (name: string) => form[name].trim() || null;
  const number = (name: string) => (/^\d+$/.test(form[name].trim()) ? Number(form[name]) : null);
  const save = async (e: FormEvent) => {
    e.preventDefault();
    setBusy(true);
    try {
      await localApi.edit(track.videoId, {
        title: form.title.trim(),
        artists: form.artists
          .split(";")
          .map((a) => a.trim())
          .filter(Boolean),
        album: text("album"),
        albumArtist: text("albumArtist"),
        genre: text("genre"),
        year: number("year"),
        trackNo: number("trackNo"),
        discNo: number("discNo"),
        cover: cover && cover !== "none" ? cover.bytes : null,
        removeCover: cover === "none",
      });
      await client.invalidateQueries({ queryKey: ["library"] });
      toast(t("local.saved"));
      close();
    } catch {
      toast(t("local.saveFailed"), "error");
      setBusy(false);
    }
  };

  return (
    <form onSubmit={(e) => void save(e)}>
      <div className="flex gap-7 max-[720px]:flex-col">
        <div className="flex w-[180px] shrink-0 flex-col items-stretch gap-2.5">
          {cover && cover !== "none" ? (
            <img src={cover.url} alt="" className="aspect-square w-full rounded-surface object-cover" />
          ) : (
            <Cover url={cover === "none" ? undefined : track.thumbnailUrl} size={180} alt="" fluid />
          )}
          <button type="button" className={smallButton} onClick={() => picker.current?.click()}>
            {t("local.cover")}
          </button>
          {(info.cover || cover) && (
            <button type="button" className={smallButton} onClick={() => setCover(cover ? null : "none")}>
              {t(cover ? "local.keepCover" : "local.removeCover")}
            </button>
          )}
          <input
            ref={picker}
            type="file"
            accept="image/jpeg,image/png"
            aria-label={t("local.cover")}
            className="hidden"
            onChange={(e) => {
              void choose(e.target.files?.[0]);
              e.target.value = "";
            }}
          />
        </div>
        <div className="grid min-w-0 flex-1 auto-rows-min grid-cols-6 gap-x-4 gap-y-3.5">
          {FIELDS.map((name) => (
            <label key={name} className={`min-w-0 ${NUMBERS.has(name) ? "col-span-2" : name === "title" ? "col-span-6" : "col-span-3"}`}>
              <span className={caps}>{t(`local.${LABEL[name] ?? name}`)}</span>
              <input
                className={`mt-1.5 w-full ${input}`}
                inputMode={NUMBERS.has(name) ? "numeric" : undefined}
                pattern={NUMBERS.has(name) ? "[0-9]*" : undefined}
                maxLength={NUMBERS.has(name) ? 4 : 300}
                required={name === "title"}
                value={form[name]}
                onChange={(e) => setForm({ ...form, [name]: e.target.value })}
              />
            </label>
          ))}
        </div>
      </div>
      <p className="mt-5 truncate font-mono text-[11px] text-fg-secondary" title={file.path}>
        {file.path}
      </p>
      <div className="mt-4 flex flex-wrap items-center justify-end gap-2.5">
        <p className="mr-auto text-[13px] text-fg-secondary">{t("tagEditor.note")}</p>
        <button type="button" className={secondaryButton} onClick={close}>
          {t("local.cancel")}
        </button>
        <button type="submit" className={primaryButton} disabled={busy}>
          {t("local.save")}
        </button>
      </div>
    </form>
  );
}

function Loaded({ id }: { id: string }) {
  const file = useLocal().data?.files.find((f) => f.track.videoId === id);
  return file ? <Form key={id} file={file} /> : null;
}

export function TagEditor() {
  const { t } = useTranslation();
  const id = useUi((s) => s.taggingId);
  return (
    <Modal open={!!id} onClose={close} title={t("local.edit")} className="!w-[820px]">
      {id && <Loaded id={id} />}
    </Modal>
  );
}
