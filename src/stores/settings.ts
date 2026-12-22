import { create } from "zustand";
import { api, DEFAULT_SETTINGS, type Settings } from "../lib/api";
import i18n from "../lib/i18n";

export const useSettings = create(() => DEFAULT_SETTINGS);

const dark = () => window.matchMedia?.("(prefers-color-scheme: dark)");

export function resolvedTheme(theme: Settings["theme"]): "dark" | "light" {
  if (theme !== "system") return theme;
  return dark()?.matches === false ? "light" : "dark";
}

function apply(settings: Settings) {
  useSettings.setState(settings);
  document.documentElement.dataset.theme = resolvedTheme(settings.theme);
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
  await api.saveSettings(settings);
}
