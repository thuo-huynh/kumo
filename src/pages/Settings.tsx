import type { ComponentType } from "react";
import { useTranslation } from "react-i18next";
import { useParams } from "react-router";
import { LinkTabs, PageTitle } from "../components/ui";
import { SETTINGS_TABS, type SettingsTab } from "../lib/settingsTabs";
import { Appearance } from "./settings/Appearance";
import { Accounts, Data, Devices, Keys } from "./settings/Other";
import { Playback, Sound } from "./settings/Playback";

const PAGES: Record<SettingsTab, ComponentType> = {
  "": Appearance,
  playback: Playback,
  sound: Sound,
  devices: Devices,
  accounts: Accounts,
  keys: Keys,
  data: Data,
};

export default function Settings() {
  const { t } = useTranslation();
  const tab = useParams().tab ?? "";
  const Shown = PAGES[tab as SettingsTab] ?? Appearance;
  return (
    <>
      <PageTitle>{t("settings.title")}</PageTitle>
      <LinkTabs
        label={t("settings.tabs")}
        tabs={Object.entries(SETTINGS_TABS).map(([id, name]) => [`/settings${id && `/${id}`}`, t(name)] as const)}
      />
      <Shown />
    </>
  );
}
