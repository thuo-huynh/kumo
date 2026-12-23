import { DropdownMenu } from "radix-ui";
import { useTranslation } from "react-i18next";
import { api, toApiError, type ExportFormat, type Track } from "../lib/api";
import { isSpotify } from "../lib/origin";
import { toast } from "../stores/ui";
import { menuContent, menuItem, secondaryButton } from "./ui";

const FORMATS: ExportFormat[] = ["m3u8", "csv", "xspf", "json"];

/** Saves these Tracks as a file another app can read. */
export function ExportMenu({
  name,
  tracks,
  className = secondaryButton,
}: {
  name: string;
  tracks: Track[];
  className?: string;
}) {
  const { t } = useTranslation();
  return (
    <DropdownMenu.Root>
      <DropdownMenu.Trigger className={className} disabled={!tracks.length}>
        {t("export.button")}
      </DropdownMenu.Trigger>
      <DropdownMenu.Portal>
        <DropdownMenu.Content align="end" className={menuContent}>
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
