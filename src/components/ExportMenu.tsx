import { DropdownMenu } from "radix-ui";
import { useTranslation } from "react-i18next";
import { api, toApiError, type ExportFormat, type Track } from "../lib/api";
import ShareIcon from "../assets/icons/share.svg?react";
import { isSpotify } from "../lib/origin";
import { toast } from "../stores/ui";
import { menuContent, menuPadding, menuItem, secondaryButton, Tip } from "./ui";

const FORMATS: ExportFormat[] = ["m3u8", "csv", "xspf", "json"];

/** Saves these Tracks as a file another app can read. */
export function ExportMenu({
  name,
  tracks,
  icon,
}: {
  name: string;
  tracks: Track[];
  /** A round button with only an icon, at this size. */
  icon?: "ring" | "small";
}) {
  const { t } = useTranslation();
  return (
    <DropdownMenu.Root>
      {icon ? (
        <Tip label={t("export.button")}>
          <DropdownMenu.Trigger
            aria-label={t("export.button")}
            disabled={!tracks.length}
            className={`flex shrink-0 items-center justify-center rounded-full hover:bg-overlay-hover disabled:opacity-40 ${
              icon === "ring" ? "size-[42px] border border-hairline-control" : "size-[38px] text-fg-secondary hover:text-fg-primary"
            }`}
          >
            <ShareIcon className="size-[18px]" />
          </DropdownMenu.Trigger>
        </Tip>
      ) : (
        <DropdownMenu.Trigger className={secondaryButton} disabled={!tracks.length}>
          {t("export.button")}
        </DropdownMenu.Trigger>
      )}
      <DropdownMenu.Portal>
        <DropdownMenu.Content align="end" collisionPadding={menuPadding} className={menuContent}>
          {FORMATS.map((format) => (
            <DropdownMenu.Item
              key={format}
              className={menuItem}
              onSelect={() => {
                if (format === "m3u8" && tracks.some((x) => isSpotify(x.videoId))) toast(t("spotify.finding"));
                api.exportTracks(name, format, tracks).then(
                  (path) => toast(t("export.saved", { path })),
                  (error) => toast(t(`error.${toApiError(error).code}`), "error"),
                );
              }}
            >
              {format.toUpperCase()}
            </DropdownMenu.Item>
          ))}
        </DropdownMenu.Content>
      </DropdownMenu.Portal>
    </DropdownMenu.Root>
  );
}
