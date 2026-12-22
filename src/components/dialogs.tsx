import { AlertDialog, Dialog } from "radix-ui";
import { useState, type FormEvent } from "react";
import { useTranslation } from "react-i18next";
import { api, type Playlist } from "../lib/api";
import { useLibraryMutation, usePlaylists } from "../lib/queries";
import { toast, useUi } from "../stores/ui";
import { dialogContent, dialogOverlay, primaryButton, secondaryButton } from "./ui";

export function NameForm({
  initial = "",
  submitLabel,
  onSubmit,
}: {
  initial?: string;
  submitLabel: string;
  onSubmit: (name: string) => void;
}) {
  const { t } = useTranslation();
  const [name, setName] = useState(initial);
  const [invalid, setInvalid] = useState(false);
  const submit = (e: FormEvent) => {
    e.preventDefault();
    if (name.trim()) onSubmit(name.trim());
    else setInvalid(true);
  };
  return (
    <form onSubmit={submit} className="mt-3 flex flex-col gap-2">
      <div className="flex gap-2">
        <input
          aria-label={t("library.name")}
          aria-invalid={invalid}
          value={name}
          maxLength={100}
          onChange={(e) => {
            setName(e.target.value);
            setInvalid(false);
          }}
          className="h-9 min-w-0 flex-1 rounded-control border border-hairline-control bg-bg-sunken px-3"
        />
        <button type="submit" className={primaryButton}>
          {submitLabel}
        </button>
      </div>
      {invalid && (
        <p role="alert" className="text-[13px] text-status-error">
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
    <Dialog.Root open={open} onOpenChange={(o) => !o && onClose()}>
      <Dialog.Portal>
        <Dialog.Overlay className={dialogOverlay} />
        <Dialog.Content className={dialogContent} aria-describedby={undefined}>
          <Dialog.Title className="font-display text-[18px] font-bold">{title}</Dialog.Title>
          <NameForm
            initial={initial}
            submitLabel={submitLabel}
            onSubmit={(name) => {
              onSubmit(name);
              onClose();
            }}
          />
        </Dialog.Content>
      </Dialog.Portal>
    </Dialog.Root>
  );
}

export function DeleteDialog({
  playlist,
  onClose,
  onConfirm,
}: {
  playlist: Playlist | null;
  onClose: () => void;
  onConfirm: (id: string) => void;
}) {
  const { t } = useTranslation();
  return (
    <AlertDialog.Root open={!!playlist} onOpenChange={(o) => !o && onClose()}>
      <AlertDialog.Portal>
        <AlertDialog.Overlay className={dialogOverlay} />
        <AlertDialog.Content className={dialogContent}>
          <AlertDialog.Title className="font-display text-[18px] font-bold">
            {t("library.deleteTitle", { name: playlist?.name })}
          </AlertDialog.Title>
          <AlertDialog.Description className="mt-2 text-fg-secondary">
            {t("library.deleteBody")}
          </AlertDialog.Description>
          <div className="mt-4 flex justify-end gap-2">
            <AlertDialog.Cancel className={secondaryButton}>{t("library.cancel")}</AlertDialog.Cancel>
            <AlertDialog.Action className={primaryButton} onClick={() => playlist && onConfirm(playlist.id)}>
              {t("library.delete")}
            </AlertDialog.Action>
          </div>
        </AlertDialog.Content>
      </AlertDialog.Portal>
    </AlertDialog.Root>
  );
}

export function AddToPlaylistDialog() {
  const { t } = useTranslation();
  const track = useUi((s) => s.addingTrack);
  const playlists = usePlaylists().data?.filter((p) => !p.isLiked) ?? [];
  const close = () => useUi.setState({ addingTrack: null });
  const add = useLibraryMutation(
    async ({ playlist }: { playlist: Pick<Playlist, "id" | "name"> }) => api.addToPlaylist(playlist.id, track!),
    (added, { playlist }) => {
      toast(t(added ? "library.added" : "library.exists", { name: playlist.name }));
      close();
    },
  );
  const create = useLibraryMutation(api.createPlaylist, (playlist) => add.mutate({ playlist }));
  return (
    <Dialog.Root open={!!track} onOpenChange={(o) => !o && close()}>
      <Dialog.Portal>
        <Dialog.Overlay className={dialogOverlay} />
        <Dialog.Content className={dialogContent} aria-describedby={undefined}>
          <Dialog.Title className="font-display text-[18px] font-bold">{t("library.addTitle")}</Dialog.Title>
          <ul className="my-3 max-h-60 overflow-y-auto">
            {playlists.map((playlist) => (
              <li key={playlist.id}>
                <button
                  type="button"
                  className="h-9 w-full truncate rounded-control px-3 text-left hover:bg-overlay-hover"
                  onClick={() => add.mutate({ playlist })}
                >
                  {playlist.name}
                </button>
              </li>
            ))}
          </ul>
          <NameForm submitLabel={t("library.create")} onSubmit={(name) => create.mutate(name)} />
        </Dialog.Content>
      </Dialog.Portal>
    </Dialog.Root>
  );
}
