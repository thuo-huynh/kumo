import { isTauri } from "@tauri-apps/api/core";
import { getCurrentWebview } from "@tauri-apps/api/webview";
import { useMemo, useSyncExternalStore } from "react";
import { create } from "zustand";
import { api, DEFAULT_SETTINGS, toApiError, type Settings } from "../lib/api";
import { HEX } from "../lib/color";
import i18n from "../lib/i18n";
import { keepInstallerLook } from "../lib/installerLook";
import {
  accentVariables,
  applyVariables,
  findTheme,
  fitAccent,
  lineAccent,
  menuAccent,
  migrateSettings,
  shapeVariables,
  themeVariables,
  type OwnTheme,
} from "../lib/theme";
import { toast } from "./ui";

export const useSettings = create(() => DEFAULT_SETTINGS);

const dark = () => window.matchMedia?.("(prefers-color-scheme: dark)");

export function resolvedTheme(theme: Settings["theme"]): "dark" | "light" {
  if (theme !== "system") return theme;
  return dark()?.matches === false ? "light" : "dark";
}

/** The Theme showing now: the chosen dark or light one, whichever the mode calls for. */
export function activeTheme(settings: Settings = useSettings.getState()): OwnTheme {
  const base = resolvedTheme(settings.theme);
  return findTheme(settings, base === "dark" ? settings.darkTheme : settings.lightTheme, base);
}

function onWindowsTheme(changed: () => void) {
  const media = dark();
  media?.addEventListener("change", changed);
  return () => media?.removeEventListener("change", changed);
}

export function useActiveTheme(): OwnTheme {
  const { theme, themes, darkTheme, lightTheme } = useSettings();
  const base = useSyncExternalStore(onWindowsTheme, () => resolvedTheme(theme));
  return useMemo(() => findTheme({ themes }, base === "dark" ? darkTheme : lightTheme, base), [themes, darkTheme, lightTheme, base]);
}

export const clampScale = (percent: number) => Math.min(150, Math.max(80, percent || 100));

let zoom = 100;
/** The Accent of the cover, while there is one to use. */
let coverAccent: string | null = null;

/** Puts the active Theme on the page. The Accent showing is kept in `useShown` for what cannot read CSS. */
function paint(settings: Settings) {
  const theme = activeTheme(settings);
  const own =
    settings.accentMode === "album" ? coverAccent : settings.accentMode === "custom" && HEX.test(settings.accentColor) ? settings.accentColor : null;
  const accent = own && fitAccent(own, theme, settings.glow);
  document.documentElement.dataset.theme = theme.base;
  applyVariables({
    ...themeVariables(theme, settings.glow),
    ...shapeVariables(settings),
    ...(accent && {
      ...accentVariables(accent),
      "--k-accent-line": lineAccent(accent, theme, settings.glow),
      "--k-accent-menu": menuAccent(accent, theme, settings.glow),
    }),
  });
  // index.html painted the background before the stylesheet was there.
  document.documentElement.style.background = "";
  delete document.documentElement.dataset.painting;
  useShown.setState({ accent: accent || theme.keys.accent });
  // Read by index.html before the first paint of the next launch.
  const background = (base: "dark" | "light") =>
    findTheme(settings, base === "dark" ? settings.darkTheme : settings.lightTheme, base).keys.background;
  localStorage.setItem(
    "kumo-paint",
    JSON.stringify({ mode: settings.theme, dark: background("dark"), light: background("light") }),
  );
  keepInstallerLook(settings, own);
}

export const useShown = create(() => ({ accent: "" }));

/** `null` goes back to the Theme's own or the chosen Accent. */
export function showCoverAccent(accent: string | null) {
  coverAccent = accent;
  paint(useSettings.getState());
}

function apply(settings: Settings) {
  useSettings.setState(settings);
  paint(settings);
  const scale = clampScale(settings.uiScale);
  if (isTauri() && scale !== zoom) {
    zoom = scale;
    void getCurrentWebview().setZoom(scale / 100);
  }
  document.documentElement.lang = settings.language;
  if (i18n.language !== settings.language) void i18n.changeLanguage(settings.language);
}

const repaint = () => paint(useSettings.getState());

export async function loadSettings() {
  const stored = await api.settings().catch(() => null);
  const settings = migrateSettings({ ...DEFAULT_SETTINGS, ...stored });
  apply(settings);
  if (stored && (stored.themePreset || stored.customTheme)) await api.saveSettings(settings).catch(() => {});
  dark()?.removeEventListener("change", repaint);
  dark()?.addEventListener("change", repaint);
}

/** The global hotkeys another program holds; the others work. */
export const useHotkeysTaken = create(() => ({ keys: [] as string[] }));

export async function checkHotkeys() {
  const keys = await api.hotkeysTaken().catch(() => null);
  useHotkeysTaken.setState({ keys: keys ?? [] });
}

export async function updateSettings(change: Partial<Settings>) {
  const settings = { ...useSettings.getState(), ...change };
  settings.windowColor = activeTheme(settings).keys.background;
  apply(settings);
  try {
    await api.saveSettings(settings);
    if ("globalHotkeys" in change) await checkHotkeys();
  } catch (error) {
    const { code, message } = toApiError(error);
    if (code !== "hotkey_taken") throw error;
    // Everything else was saved; the hotkeys were turned off again.
    apply({ ...useSettings.getState(), globalHotkeys: false });
    useHotkeysTaken.setState({ keys: [] });
    toast(i18n.t("error.hotkey_taken", { keys: message }), "error");
  }
}

/** Puts a Theme in the slot of its kind, and switches to that kind unless Windows decides. */
export function wearTheme({ id, base }: Pick<OwnTheme, "id" | "base">, more: Partial<Settings> = {}) {
  const following = useSettings.getState().theme === "system";
  return updateSettings({
    ...more,
    [base === "dark" ? "darkTheme" : "lightTheme"]: id,
    ...(following ? {} : { theme: base }),
  });
}
