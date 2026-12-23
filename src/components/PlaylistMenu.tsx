import { DropdownMenu } from "radix-ui";
import { useState } from "react";
import { useTranslation } from "react-i18next";
import EditIcon from "../assets/icons/edit.svg?react";
import MoreIcon from "../assets/icons/more.svg?react";
import TrashIcon from "../assets/icons/trash.svg?react";
import { api, type Playlist } from "../lib/api";
import { useLibraryMutation } from "../lib/queries";
import { DeleteDialog, NameDialog } from "./dialogs";
import { menuContent, menuPadding, menuItem, Tip } from "./ui";

/** Renames or deletes a Library playlist. */
export function PlaylistMenu({ playlist, className, deleted }: { playlist: Playlist; className: string; deleted?: () => void }) {
  const { t } = useTranslation();
  const [open, setOpen] = useState<"rename" | "delete" | null>(null);
  const rename = useLibraryMutation((name: string) => api.renamePlaylist(playlist.id, name));
  const remove = useLibraryMutation(api.deletePlaylist, deleted);
  const label = t("library.actions", { name: playlist.name });
  const close = () => setOpen(null);
  return (
    <>
      <DropdownMenu.Root>
        <Tip label={label}>
          <DropdownMenu.Trigger aria-label={label} className={`flex shrink-0 items-center justify-center rounded-full hover:bg-overlay-hover ${className}`}>
            <MoreIcon className="size-[18px]" />
          </DropdownMenu.Trigger>
        </Tip>
        <DropdownMenu.Portal>
          <DropdownMenu.Content align="end" collisionPadding={menuPadding} className={menuContent}>
            <DropdownMenu.Item className={menuItem} onSelect={() => setOpen("rename")}>
              <EditIcon aria-hidden className="size-[18px] text-fg-secondary" />
              {t("library.rename")}
            </DropdownMenu.Item>
            <DropdownMenu.Item className={menuItem} onSelect={() => setOpen("delete")}>
              <TrashIcon aria-hidden className="size-[18px] text-fg-secondary" />
              {t("library.delete")}
            </DropdownMenu.Item>
          </DropdownMenu.Content>
        </DropdownMenu.Portal>
      </DropdownMenu.Root>
      <NameDialog
        open={open === "rename"}
        onClose={close}
        title={t("library.rename")}
        initial={playlist.name}
        submitLabel={t("library.rename")}
        onSubmit={(name) => rename.mutate(name)}
      />
      <DeleteDialog playlist={open === "delete" ? playlist : null} onClose={close} onConfirm={(id) => remove.mutate(id)} />
    </>
  );
}
