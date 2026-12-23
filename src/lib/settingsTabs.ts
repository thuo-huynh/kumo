/** By the last part of the address; the first is what `/settings` opens. */
export const SETTINGS_TABS = {
  "": "settings.appearance",
  playback: "settings.playback",
  sound: "settings.sound",
  devices: "settings.devices",
  accounts: "settings.accounts",
  keys: "settings.keys",
  data: "settings.data",
} as const;
export type SettingsTab = keyof typeof SETTINGS_TABS;
