/** The Themes there are: Kumo's own and the user's, with the way in and out as files. */
import { useRef } from "react";
import { useTranslation } from "react-i18next";
import { Link } from "react-router";
import EditIcon from "../assets/icons/edit.svg?react";
import PlusIcon from "../assets/icons/plus.svg?react";
import { newThemeId, ownThemes, validTheme, type OwnTheme, type Theme } from "../lib/theme";
import { PRESETS } from "../lib/themes";
import { useActiveTheme, useSettings, wearTheme } from "../stores/settings";
import { toast } from "../stores/ui";
import { ThemeTile } from "./ThemeTile";
import { Row, smallButton, Tip } from "./ui";

/** Kumo's Themes by id, with their names in the user's language, then the user's own. */
export function useThemes(): OwnTheme[] {
  const { t } = useTranslation();
  const themes = useSettings((s) => s.themes);
  return [...Object.entries(PRESETS).map(([id, theme]) => ({ id, name: t(`themes.${id as "volt"}`), ...theme })), ...ownThemes({ themes })];
}

export function saveThemeFile({ name, base, keys }: Theme) {
  const link = document.createElement("a");
  link.href = URL.createObjectURL(new Blob([JSON.stringify({ name, base, keys }, null, 2)], { type: "application/json" }));
  link.download = `${name.replace(/[\\/:*?"<>|]/g, "-")}.kumo-theme.json`;
  link.click();
  URL.revokeObjectURL(link.href);
}

/** Reads a theme file the user picks. */
export function ImportTheme({ onTheme, className = smallButton }: { onTheme: (theme: Theme) => void; className?: string }) {
  const { t } = useTranslation();
  const file = useRef<HTMLInputElement>(null);
  const load = async (chosen: File | undefined) => {
    if (!chosen) return;
    let theme: Theme | null = null;
    try {
      theme = validTheme(JSON.parse(await chosen.text()));
    } catch {
      // Reported below.
    }
    if (theme) onTheme(theme);
    else toast(t("themes.badFile"), "error");
  };
  return (
    <>
      <button type="button" className={className} onClick={() => file.current?.click()}>
        {t("themes.import")}
      </button>
      <input
        ref={file}
        type="file"
        accept=".json,application/json"
        aria-label={t("themes.import")}
        className="hidden"
        onChange={(e) => {
          void load(e.target.files?.[0]);
          e.target.value = "";
        }}
      />
    </>
  );
}

export function ThemeGrid() {
  const { t } = useTranslation();
  const worn = useActiveTheme().id;
  return (
    <div className="grid grid-cols-[repeat(auto-fill,minmax(150px,1fr))] gap-x-5 gap-y-5">
      {useThemes().map((theme) => (
        <ThemeTile
          key={theme.id}
          theme={theme}
          name={theme.name}
          kind={t(`themes.${theme.base}`)}
          worn={worn === theme.id}
          onWear={() => void wearTheme(theme)}
        >
          {!(theme.id in PRESETS) && (
            <Tip label={t("themes.edit", { name: theme.name })}>
              <Link
                to={`/settings/theme/${theme.id}`}
                aria-label={t("themes.edit", { name: theme.name })}
                className="ml-auto rounded-full p-1 text-fg-secondary hover:bg-overlay-hover hover:text-fg-primary"
              >
                <EditIcon className="size-4" />
              </Link>
            </Tip>
          )}
        </ThemeTile>
      ))}
      <Link
        to="/settings/theme/new"
        className="flex aspect-[1.45] flex-col items-center justify-center gap-2 rounded-surface border border-dashed border-hairline-control font-semibold hover:bg-overlay-hover"
      >
        <PlusIcon className="size-5" />
        {t("themes.create")}
      </Link>
    </div>
  );
}

export function ThemeFileRow() {
  const { t } = useTranslation();
  const themes = useThemes();
  const worn = useActiveTheme().id;
  const add = (theme: Theme) => {
    const own = { ...theme, id: newThemeId() };
    void wearTheme(own, { themes: [...useSettings.getState().themes, own] });
  };
  return (
    <Row title={t("settings.themeFile")}>
      <div className="flex gap-2">
        <ImportTheme onTheme={add} />
        <button type="button" className={smallButton} onClick={() => saveThemeFile(themes.find((x) => x.id === worn)!)}>
          {t("themes.export")}
        </button>
      </div>
    </Row>
  );
}
