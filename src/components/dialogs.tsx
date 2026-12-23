import { useState, type FormEvent } from "react";
import { useTranslation } from "react-i18next";
import PlusIcon from "../assets/icons/plus.svg?react";
import { api, type Playlist } from "../lib/api";
import { useAddToPlaylist } from "../lib/libraryActions";
import { useLibraryMutation, usePlaylists } from "../lib/queries";
import { useUi } from "../stores/ui";
import { Confirm, input, Modal, primaryButton } from "./ui";

export function NameForm({ initial = "", submitLabel, onSubmit }: { initial?: string; submitLabel: string; onSubmit: (name: string) => void }) {
  const { t } = useTranslation();
  const [name, setName] = useState(initial);
  const [invalid, setInvalid] = useState(false);
  const submit = (e: FormEvent) => {
    e.preventDefault();
    if (name.trim()) onSubmit(name.trim());
    else setInvalid(true);
  };
  return (
    <form onSubmit={submit} className="flex flex-col gap-2">
      <div className="flex gap-2.5">
        <input
          aria-label={t("library.name")}
          placeholder={t("library.name")}
          aria-invalid={invalid}
          value={name}
          maxLength={100}
          onChange={(e) => {
            setName(e.target.value);
            setInvalid(false);
          }}
          className={`!h-11 flex-1 ${input}`}
        />
        <button type="submit" className={primaryButton}>
          {submitLabel}
        </button>
      </div>
      {invalid && (
        <p role="alert" className="text-[14px] text-status-error">
          {t("library.nameRequired")}
        </p>
      )}
    </form>
  );
}

export function NameDialog({
  open,
  onClose,
  title,
  initial,
  submitLabel,
  onSubmit,
}: {
  open: boolean;
  onClose: () => void;
  title: string;
  initial?: string;
  submitLabel: string;
  onSubmit: (name: string) => void;
}) {
  return (
    <Modal open={open} onClose={onClose} title={title}>
      <NameForm
        initial={initial}
        submitLabel={submitLabel}
        onSubmit={(name) => {
          onSubmit(name);
          onClose();
        }}
      />
    </Modal>
  );
}

export function DeleteDialog({
  playlist,
  onClose,
  onConfirm,
}: {
  playlist: Pick<Playlist, "id" | "name"> | null;
  onClose: () => void;
  onConfirm: (id: string) => void;
}) {
  const { t } = useTranslation();
  return (
    <Confirm
      open={!!playlist}
      title={t("library.deleteTitle", { name: playlist?.name })}
      body={t("library.deleteBody")}
      action={t("library.delete")}
      onClose={onClose}
      onConfirm={() => playlist && onConfirm(playlist.id)}
    />
  );
}

export function AddToPlaylistDialog() {
  const { t } = useTranslation();
  const track = useUi((s) => s.addingTrack);
  const playlists = usePlaylists().data?.filter((p) => !p.isLiked) ?? [];
  const close = () => useUi.setState({ addingTrack: null });
  const add = useAddToPlaylist(close);
  const create = useLibraryMutation(api.createPlaylist, (playlist) => track && add.mutate({ playlist, track }));
  return (
    <Modal open={!!track} onClose={close} title={t("library.addTitle")} about={track?.title}>
      <ul className="-mx-3 mb-5 max-h-72 overflow-y-auto">
        {playlists.map((playlist) => (
          <li key={playlist.id}>
            <button
              type="button"
              aria-label={playlist.name}
              className="flex h-12 w-full items-center gap-3 rounded-surface px-3 text-left font-semibold hover:bg-overlay-hover"
              onClick={() => track && add.mutate({ playlist, track })}
            >
              <PlusIcon aria-hidden className="size-4 shrink-0 text-fg-secondary" />
              <span className="min-w-0 flex-1 truncate">{playlist.name}</span>
              <span className="font-mono text-[12px] text-fg-secondary">{playlist.trackCount}</span>
            </button>
          </li>
        ))}
      </ul>
      <NameForm submitLabel={t("library.create")} onSubmit={(name) => create.mutate(name)} />
    </Modal>
  );
}
