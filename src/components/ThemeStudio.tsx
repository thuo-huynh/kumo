import { useRef } from "react";
import { useTranslation } from "react-i18next";
import { FONTS, KEYS, PRESETS, validTheme, type Theme } from "../lib/theme";
import { updateSettings, useSettings } from "../stores/settings";
import { toast } from "../stores/ui";
import { secondaryButton } from "./ui";

const BLANK: Theme = {
  name: "Kumo",
  base: "dark",
  keys: { background: "#0b0e12", surface: "#13171d", text: "#eaf1f8", outline: "#eaf1f8", accent: "#7cd4ff" },
  radius: 12,
};

export function ThemeStudio() {
  const { t } = useTranslation();
  const preset = useSettings((s) => s.themePreset);
  const custom = validTheme(useSettings((s) => s.customTheme));
  const file = useRef<HTMLInputElement>(null);
  const current = custom ?? PRESETS[preset] ?? BLANK;
  /** Editing turns whatever is showing into the custom Theme, derived from its five keys. */
  const edit = (change: Partial<Theme>) =>
    void updateSettings({
      themePreset: "",
      customTheme: { name: current.name, base: current.base, keys: current.keys, radius: current.radius, font: current.font, ...change },
    });

  const load = async (chosen: File | undefined) => {
    if (!chosen) return;
    let theme: Theme | null = null;
    try {
      theme = validTheme(JSON.parse(await chosen.text()));
    } catch {
      // Reported below.
    }
    if (!theme) return toast(t("themes.badFile"), "error");
    await updateSettings({ themePreset: "", customTheme: theme });
  };

  const save = () => {
    const link = document.createElement("a");
    link.href = URL.createObjectURL(new Blob([JSON.stringify(current, null, 2)], { type: "application/json" }));
    link.download = `${current.name}.kumo-theme.json`;
    link.click();
    URL.revokeObjectURL(link.href);
  };

  return (
    <fieldset className="mt-6 max-w-xl">
      <legend className="mb-2 font-semibold">{t("themes.title")}</legend>
      <div className="flex flex-wrap gap-2">
        {[["", t("themes.none")], ...Object.entries(PRESETS).map(([id, theme]) => [id, theme.name])].map(([id, name]) => (
          <button
            key={id}
            type="button"
            aria-pressed={!custom && preset === id}
            className={`${secondaryButton} aria-pressed:border-accent aria-pressed:bg-accent-tint`}
            onClick={() => void updateSettings({ themePreset: id, customTheme: null })}
          >
            {name}
          </button>
        ))}
      </div>
      <div className="mt-3 flex flex-wrap gap-4">
        {KEYS.map((key) => (
          <label key={key} className="flex items-center gap-2 text-[13px]">
            <input
              type="color"
              value={current.keys[key].toLowerCase()}
              onChange={(e) => edit({ keys: { ...current.keys, [key]: e.target.value } })}
            />
            {t(`themes.${key}`)}
          </label>
        ))}
      </div>
      <div className="mt-3 flex flex-wrap items-center gap-4 text-[13px]">
        <label className="flex items-center gap-2">
          {t("themes.radius")}
          <input type="range" min={0} max={24} value={current.radius ?? 12} onChange={(e) => edit({ radius: Number(e.target.value) })} />
        </label>
        <label className="flex items-center gap-2">
          {t("themes.font")}
          <select className="rounded-control border border-hairline-control bg-bg-base px-2 py-1" value={current.font ?? ""} onChange={(e) => edit({ font: e.target.value })}>
            {FONTS.map((font) => (
              <option key={font} value={font}>
                {font || "Bricolage Grotesque"}
              </option>
            ))}
          </select>
        </label>
        <button type="button" className={secondaryButton} onClick={save}>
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
