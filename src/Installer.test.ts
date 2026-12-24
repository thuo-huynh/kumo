/** What Kumo leaves for its installer to wear. */
import { readFileSync } from "node:fs";
import { beforeEach, expect, it, vi } from "vitest";
import { DEFAULT_SETTINGS, type Settings } from "./lib/api";
import { contrast } from "./lib/color";
import type { InstallerLook } from "./lib/installerLook";
import { PRESETS } from "./lib/themes";
import { loadSettings, showCoverAccent, updateSettings } from "./stores/settings";

const invoke = vi.hoisted(() => vi.fn());
vi.mock("@tauri-apps/api/core", () => ({ invoke, isTauri: () => false }));

const looks = () => invoke.mock.calls.filter(([c]) => c === "installer_look_set").map(([, args]) => args.look as InstallerLook);
const last = () => looks().at(-1)!;
let stored: Partial<Settings>;

beforeEach(async () => {
  stored = {};
  invoke.mockReset().mockImplementation(async (command: string) => (command === "settings_get" ? { ...DEFAULT_SETTINGS, ...stored } : null));
  showCoverAccent(null);
  await loadSettings();
});

it("keeps the chosen dark and light Themes, and the mode", async () => {
  await updateSettings({ theme: "system", darkTheme: "dusk", lightTheme: "snow", glow: "off" });
  expect(last().mode).toBe("system");
  expect(last().dark).toMatchObject({ background: "#0E0908", surface: "#1F1613", accent: "#FF9466", onAccent: "#210B02", glow1: "#0e0908" });
  expect(last().light).toMatchObject({ background: "#ECEFF4", accent: "#2F5F9E" });
});

it("keeps a Theme of the user's own", async () => {
  const own = { id: "own-1", name: "Mine", base: "dark" as const, keys: { ...PRESETS.volt.keys, background: "#101820", accent: "#ff8800" } };
  await updateSettings({ themes: [own], darkTheme: "own-1", glow: "off" });
  expect(last().dark).toMatchObject({ background: "#101820", accent: "#ff8800" });
});

it("keeps the user's Accent or the cover's, readable on both", async () => {
  await updateSettings({ accentMode: "custom", accentColor: "#ffd84d" });
  expect(last().dark.accent).toBe("#ffd84d");
  expect(contrast(last().light.accent, last().light.background)).toBeGreaterThanOrEqual(4.5);
  await updateSettings({ accentMode: "album" });
  showCoverAccent("#6cc8ff");
  expect(last().dark.accent).toBe("#6cc8ff");
  expect(contrast(last().dark.onAccent, last().dark.accent)).toBeGreaterThanOrEqual(4.5);
});

it("writes nothing again while nothing changed, and again after a backup came back", async () => {
  await updateSettings({ darkTheme: "nord" });
  const before = looks().length;
  await updateSettings({ compact: true });
  showCoverAccent("#6cc8ff");
  expect(looks()).toHaveLength(before);
  stored = { darkTheme: "sepia" };
  await loadSettings();
  expect(looks()).toHaveLength(before + 1);
  expect(last().dark.background).toBe("#15110D");
});

it("goes on when the file cannot be written", async () => {
  invoke.mockImplementation(async (command: string) => {
    if (command === "installer_look_set") throw { code: "internal", message: "read-only" };
    return null;
  });
  await expect(updateSettings({ darkTheme: "wisteria" })).resolves.toBeUndefined();
});

it("matches what the installer falls back to when there is no file", async () => {
  const known = readFileSync("src-tauri/installer/ui/src/look.rs", "utf8");
  const fallback = (name: string) => {
    const fields = known.split(`const ${name}: Look = Look {`)[1].split("};")[0];
    return Object.fromEntries(
      [...fields.matchAll(/(\w+): \[0x(\w\w), 0x(\w\w), 0x(\w\w)\]/g)].map(([, key, r, g, b]) => [key.replace("on_accent", "onAccent"), `#${r}${g}${b}`]),
    );
  };
  await updateSettings({ theme: "dark" });
  const lower = (look: object) => Object.fromEntries(Object.entries(look).map(([key, value]) => [key, String(value).toLowerCase()]));
  expect(lower(last().dark)).toEqual(fallback("VOLT"));
  expect(lower(last().light)).toEqual(fallback("PAPER"));
});
