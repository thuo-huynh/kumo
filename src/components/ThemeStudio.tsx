import { useRef } from "react";
import { useTranslation } from "react-i18next";
import { newThemeId, ownThemes, validTheme, type OwnTheme, type Theme } from "../lib/theme";
import { PRESETS } from "../lib/themes";
import { useActiveTheme, useSettings, wearTheme } from "../stores/settings";
import { toast } from "../stores/ui";
import { secondaryButton } from "./ui";

/** Kumo's Themes by id, with their names in the user's language, then the user's own. */
export function useThemes(): OwnTheme[] {
  const { t } = useTranslation();
  const themes = useSettings((s) => s.themes);
  return [...Object.entries(PRESETS).map(([id, theme]) => ({ id, name: t(`themes.${id as "volt"}`), ...theme })), ...ownThemes({ themes })];
}

export function saveTheme({ name, base, keys }: Theme) {
  const link = document.createElement("a");
  link.href = URL.createObjectURL(new Blob([JSON.stringify({ name, base, keys }, null, 2)], { type: "application/json" }));
  link.download = `${name}.kumo-theme.json`;
  link.click();
  URL.revokeObjectURL(link.href);
}

export function ThemeStudio() {
  const { t } = useTranslation();
  const themes = useThemes();
  const worn = useActiveTheme().id;
  const file = useRef<HTMLInputElement>(null);

  const load = async (chosen: File | undefined) => {
    if (!chosen) return;
    let theme: Theme | null = null;
    try {
      theme = validTheme(JSON.parse(await chosen.text()));
    } catch {
      // Reported below.
    }
    if (!theme) return toast(t("themes.badFile"), "error");
    const own = { ...theme, id: newThemeId() };
    await wearTheme(own, { themes: [...useSettings.getState().themes, own] });
  };

  return (
    <fieldset className="mt-6 max-w-xl">
      <legend className="mb-2 font-semibold">{t("themes.title")}</legend>
      <div className="flex flex-wrap gap-2">
        {themes.map((theme) => (
          <button
            key={theme.id}
            type="button"
            aria-pressed={worn === theme.id}
            className={`${secondaryButton} aria-pressed:border-accent aria-pressed:bg-accent-tint`}
            onClick={() => void wearTheme(theme)}
          >
            {theme.name}
          </button>
        ))}
      </div>
      <div className="mt-3 flex flex-wrap items-center gap-4 text-[13px]">
        <button type="button" className={secondaryButton} onClick={() => saveTheme(themes.find((x) => x.id === worn)!)}>
          {t("themes.export")}
        </button>
        <button type="button" className={secondaryButton} onClick={() => file.current?.click()}>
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
      </div>
    </fieldset>
  );
}
