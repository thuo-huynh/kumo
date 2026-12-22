import { isTauri } from "@tauri-apps/api/core";
import { getCurrentWebview } from "@tauri-apps/api/webview";
import { create } from "zustand";
import { api, DEFAULT_SETTINGS, toApiError, type Settings } from "../lib/api";
import i18n from "../lib/i18n";
import { applyTheme, PRESETS, validTheme, type Theme } from "../lib/theme";
import { toast } from "./ui";

export const useSettings = create(() => DEFAULT_SETTINGS);

const dark = () => window.matchMedia?.("(prefers-color-scheme: dark)");

export function resolvedTheme(theme: Settings["theme"]): "dark" | "light" {
  if (theme !== "system") return theme;
  return dark()?.matches === false ? "light" : "dark";
}

/** The custom or preset Theme in use; it brings its own dark or light base. */
export function activeTheme(settings: Settings = useSettings.getState()): Theme | null {
  return validTheme(settings.customTheme) ?? PRESETS[settings.themePreset] ?? null;
}

export const clampScale = (percent: number) => Math.min(150, Math.max(80, percent || 100));

let zoom = 100;

function apply(settings: Settings) {
  useSettings.setState(settings);
  const theme = activeTheme(settings);
  document.documentElement.dataset.theme = theme?.base ?? resolvedTheme(settings.theme);
  applyTheme(theme);
  const scale = clampScale(settings.uiScale);
  if (isTauri() && scale !== zoom) {
    zoom = scale;
    void getCurrentWebview().setZoom(scale / 100);
  }
  document.documentElement.lang = settings.language;
  // Read by index.html before the first paint of the next launch.
  localStorage.setItem("kumo-theme", settings.theme);
  if (i18n.language !== settings.language) void i18n.changeLanguage(settings.language);
}

export async function loadSettings() {
  apply(await api.settings().catch(() => DEFAULT_SETTINGS));
  dark()?.addEventListener("change", () => apply(useSettings.getState()));
}

export async function updateSettings(change: Partial<Settings>) {
  const settings = { ...useSettings.getState(), ...change };
  apply(settings);
  try {
    await api.saveSettings(settings);
  } catch (error) {
    const { code, message } = toApiError(error);
    if (code !== "hotkey_taken") throw error;
    // Everything else was saved; the hotkeys were turned off again.
    apply({ ...useSettings.getState(), globalHotkeys: false });
    toast(i18n.t("error.hotkey_taken", { keys: message }), "error");
  }
}
