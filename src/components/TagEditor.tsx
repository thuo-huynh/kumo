/** Edits the tags of a local file. Nothing is written before Save. */
import { Dialog } from "radix-ui";
import { useRef, useState, type FormEvent } from "react";
import { useTranslation } from "react-i18next";
import { useQueryClient } from "@tanstack/react-query";
import { localApi, useLocal, type LocalFile } from "../lib/local";
import { toast, useUi } from "../stores/ui";
import { Cover } from "./Cover";
import { dialogContent, dialogOverlay, primaryButton, secondaryButton } from "./ui";

const FIELDS = ["title", "artists", "album", "albumArtist", "year", "genre", "trackNo", "discNo"] as const;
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
    <form onSubmit={(e) => void save(e)} className="mt-3 flex max-h-[70vh] flex-col gap-2 overflow-y-auto">
      <div className="flex items-center gap-3">
        {cover && cover !== "none" ? (
          <img src={cover.url} alt="" className="size-20 rounded-surface object-cover" />
        ) : (
          <Cover url={cover === "none" ? undefined : track.thumbnailUrl} size={80} alt="" />
        )}
        <div className="flex flex-col gap-2">
          <button type="button" className={secondaryButton} onClick={() => picker.current?.click()}>
            {t("local.cover")}
          </button>
          {(info.cover || cover) && (
            <button type="button" className={secondaryButton} onClick={() => setCover(cover ? null : "none")}>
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
      </div>
      {FIELDS.map((name) => (
        <label key={name} className="text-[13px] text-fg-secondary">
          {t(`local.${LABEL[name] ?? name}`)}
          <input
            className="mt-0.5 block h-9 w-full rounded-control border border-hairline-control bg-bg-base px-3 text-fg-primary"
            inputMode={NUMBERS.has(name) ? "numeric" : undefined}
            pattern={NUMBERS.has(name) ? "[0-9]*" : undefined}
            maxLength={NUMBERS.has(name) ? 4 : 300}
            required={name === "title"}
            value={form[name]}
            onChange={(e) => setForm({ ...form, [name]: e.target.value })}
          />
        </label>
      ))}
      <p className="truncate font-mono text-[11px] text-fg-secondary" title={file.path}>
        {file.path}
      </p>
      <div className="flex justify-end gap-2">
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
    <Dialog.Root open={!!id} onOpenChange={(open) => !open && close()}>
      <Dialog.Portal>
        <Dialog.Overlay className={dialogOverlay} />
        <Dialog.Content className={dialogContent} aria-describedby={undefined}>
          <Dialog.Title className="font-display text-[18px] font-bold">{t("local.edit")}</Dialog.Title>
          {id && <Loaded id={id} />}
        </Dialog.Content>
      </Dialog.Portal>
    </Dialog.Root>
  );
}
