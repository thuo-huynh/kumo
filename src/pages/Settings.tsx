import { useState } from "react";
import { useQuery } from "@tanstack/react-query";
import { useTranslation } from "react-i18next";
import { useNavigate } from "react-router";
import { Equalizer } from "../components/Equalizer";
import { Backup } from "../components/Backup";
import { HistorySettings } from "../components/History";
import { DownloadSettings } from "../components/Downloads";
import { Blocked, Proxy } from "../components/Network";
import { Premium } from "../components/Premium";
import { Spotify } from "../components/Spotify";
import { LastFm, Scrobbling } from "../components/Scrobbling";
import { ThemeStudio } from "../components/ThemeStudio";
import { JamSettings } from "../components/Jam";
import { RadioSettings } from "../components/RadioSettings";
import { RemoteSettings } from "../components/Remote";
import { OutputSettings } from "../components/Output";
import { Updates } from "../components/Updates";
import { SPEEDS, speedOf } from "../lib/speed";
import { ACTIONS, bindings, combo, type Action } from "../lib/shortcuts";
import { api, type Settings as Model } from "../lib/api";
import { toApiError } from "../lib/api";
import { clampScale, updateSettings, useSettings } from "../stores/settings";
import { toast } from "../stores/ui";
import { PageTitle, secondaryButton } from "../components/ui";

/** Native radios give arrow-key navigation and grouping for free. */
function Choice<K extends "language" | "theme" | "accentMode" | "audioEngine">({
  name,
  label,
  options,
}: {
  name: K;
  label: string;
  options: [Model[K], string][];
}) {
  const { t } = useTranslation();
  const value = useSettings((s) => s[name]);
  return (
    <fieldset className="mt-6">
      <legend className="mb-2 font-semibold">{label}</legend>
      <div className="flex gap-2">
        {options.map(([option, text]) => (
          <label
            key={option}
            className="flex h-9 items-center gap-2 rounded-control border border-hairline-control px-4 has-checked:border-accent has-checked:bg-accent-tint"
          >
            <input
              type="radio"
              name={name}
              className="accent-(--k-accent-base)"
              checked={value === option}
              onChange={() =>
                updateSettings({ [name]: option }).catch((e) => toast(t(`error.${toApiError(e).code}`), "error"))
              }
            />
            {text}
          </label>
        ))}
      </div>
    </fieldset>
  );
}

const ORDERS = ["lrclib", "lrclibnetease", "neteaselrclib"] as const;

function LyricsOrder() {
  const { t } = useTranslation();
  const order = useSettings((s) => s.lyricsOrder);
  return (
    <div className="mt-3 max-w-xl">
      <p className="text-[13px] text-fg-tertiary">{t("lyricsOrder.about")}</p>
      <select
        aria-label={t("lyricsOrder.title")}
        className="mt-3 h-9 rounded-control border border-hairline-control bg-bg-base px-2 text-[13px]"
        value={order}
        onChange={(e) => void updateSettings({ lyricsOrder: e.target.value as Model["lyricsOrder"] })}
      >
        {ORDERS.map((value) => (
          <option key={value} value={value}>
            {t(`lyricsOrder.${value}`)}
          </option>
        ))}
      </select>
    </div>
  );
}

function DiscordSettings() {
  const { t } = useTranslation();
  const on = useSettings((s) => s.discordPresence);
  const appId = useSettings((s) => s.discordAppId);
  return (
    <div className="max-w-xl">
      <Toggle name="discordPresence" label={t("discord.show")} />
      {on && (
        <>
          <label className="mt-3 flex items-center gap-2">
            {t("discord.appId")}
            <input
              inputMode="numeric"
              className="h-9 w-56 rounded-control border border-hairline-control bg-bg-base px-3 text-[13px]"
              value={appId}
              onChange={(e) => void updateSettings({ discordAppId: e.target.value.replace(/\D/g, "") })}
            />
          </label>
          <p className="mt-2 text-[13px] text-fg-tertiary">{t("discord.hint")}</p>
        </>
      )}
    </div>
  );
}

function Toggle({
  name,
  label,
  disabled,
}: {
  name: "closeToTray" | "autostart" | "startHidden" | "notifyTrackChange" | "globalHotkeys" | "compact" | "sponsorBlock" | "skipExplicit" | "normalize" | "autoMix" | "discordPresence";
  label: string;
  disabled?: boolean;
}) {
  const { t } = useTranslation();
  const checked = useSettings((s) => s[name]);
  return (
    <label className={`mt-3 flex items-center gap-2 ${disabled ? "text-fg-disabled" : ""}`}>
      <input
        type="checkbox"
        className="accent-(--k-accent-base)"
        checked={checked}
        disabled={disabled}
        onChange={(e) =>
          updateSettings({ [name]: e.target.checked }).catch((error) =>
            toast(t(`error.${toApiError(error).code}`), "error"),
          )
        }
      />
      {label}
    </label>
  );
}

function Shortcuts() {
  const { t } = useTranslation();
  const shortcuts = useSettings((s) => s.shortcuts);
  const [recording, setRecording] = useState<Action | null>(null);
  const bound = bindings(shortcuts);
  const save = (next: Partial<Record<string, string>>) =>
    updateSettings({ shortcuts: next }).catch((error) => toast(t(`error.${toApiError(error).code}`), "error"));

  return (
    <fieldset className="mt-6 max-w-md">
      <legend className="mb-2 font-semibold">{t("shortcuts.title")}</legend>
      {ACTIONS.map((action) => (
        <div key={action} className="flex h-9 items-center justify-between gap-3">
          <span>{t(`shortcuts.${action}`)}</span>
          <button
            type="button"
            aria-label={t("shortcuts.change", { name: t(`shortcuts.${action}`) })}
            className={secondaryButton}
            onClick={() => setRecording(action)}
            onBlur={() => setRecording(null)}
            onKeyDown={(e) => {
              if (recording !== action) return;
              e.preventDefault();
              e.stopPropagation();
              const pressed = combo(e);
              if (!pressed) return;
              setRecording(null);
              if (pressed === "Escape") return;
              const taken = ACTIONS.find((a) => a !== action && bound[a] === pressed);
              if (taken) toast(t("shortcuts.taken", { keys: pressed, name: t(`shortcuts.${taken}`) }), "error");
              else void save({ ...shortcuts, [action]: pressed });
            }}
          >
            {recording === action ? t("shortcuts.press") : bound[action]}
          </button>
        </div>
      ))}
      <button type="button" className={`mt-2 ${secondaryButton}`} onClick={() => void save({})}>
        {t("shortcuts.reset")}
      </button>
    </fieldset>
  );
}

const Group = ({ title }: { title: string }) => (
  <h2 className="mt-10 border-b border-hairline-subtle pb-1 font-display text-[22px] font-bold">{title}</h2>
);

export default function Settings() {
  const navigate = useNavigate();
  const { t } = useTranslation();
  const scale = clampScale(useSettings((s) => s.uiScale));
  const info = useQuery({ queryKey: ["appInfo"], queryFn: () => api.appInfo().catch(() => null) });
  const version = info.data?.version ?? "";
  const autostart = useSettings((s) => s.autostart);
  const engine = useSettings((s) => s.audioEngine);
  const speed = useSettings((s) => s.playbackSpeed) || 100;
  const crossfade = useSettings((s) => s.crossfadeSec);
  return (
    <>
      <PageTitle>{t("settings.title")}</PageTitle>
      <Group title={t("settings.appearance")} />
      <Choice
        name="language"
        label={t("settings.language")}
        options={[
          ["vi", "Tiếng Việt"],
          ["en", "English"],
        ]}
      />
      <Choice
        name="theme"
        label={t("settings.theme")}
        options={[
          ["dark", t("settings.dark")],
          ["light", t("settings.light")],
          ["system", t("settings.system")],
        ]}
      />
      <Choice
        name="accentMode"
        label={t("settings.accent")}
        options={[
          ["fixed", t("settings.fixed")],
          ["album", t("settings.album")],
        ]}
      />
      <ThemeStudio />
      <label className="mt-4 flex items-center gap-2">
        {t("settings.scale")}
        <input
          type="range"
          min={80}
          max={150}
          step={10}
          value={scale}
          onChange={(e) => void updateSettings({ uiScale: Number(e.target.value) })}
        />
        {scale}%
      </label>
      <Toggle name="compact" label={t("settings.compact")} />
      <Group title={t("settings.playback")} />
      <Choice
        name="audioEngine"
        label={t("settings.audioEngine")}
        options={[
          ["webview", t("settings.engineWebview")],
          ["native", t("settings.engineNative")],
        ]}
      />
      <p className="mt-2 max-w-xl text-[13px] text-fg-tertiary">{t("settings.engineHint")}</p>
      <Toggle name="normalize" label={t("settings.normalize")} disabled={engine !== "native"} />
      <label className={`mt-4 flex items-center gap-2 ${engine === "native" ? "" : "text-fg-disabled"}`}>
        {t("settings.crossfade")}
        <input
          type="range"
          min={0}
          max={12}
          step={1}
          disabled={engine !== "native"}
          value={crossfade}
          onChange={(e) => void updateSettings({ crossfadeSec: Number(e.target.value) })}
        />
        {crossfade ? t("settings.seconds", { count: crossfade }) : t("settings.off")}
      </label>
      <Toggle name="autoMix" label={t("settings.autoMix")} disabled={engine !== "native"} />
      <label className="mt-4 flex items-center gap-2">
        {t("settings.speed")}
        <select
          className="h-9 rounded-control border border-hairline-control bg-bg-base px-2 text-[13px]"
          value={speed}
          onChange={(e) => void updateSettings({ playbackSpeed: Number(e.target.value) })}
        >
          {SPEEDS.map((percent) => (
            <option key={percent} value={percent}>
              {speedOf(percent)}×
            </option>
          ))}
        </select>
      </label>
      <Equalizer />
      <OutputSettings />
      <Toggle name="sponsorBlock" label={t("settings.sponsorBlock")} />
      <Toggle name="skipExplicit" label={t("settings.skipExplicit")} />
      <Blocked />
      <RadioSettings />
      <fieldset className="mt-4">
        <legend className="font-semibold">{t("settings.windows")}</legend>
        <Toggle name="closeToTray" label={t("settings.closeToTray")} />
        <Toggle name="autostart" label={t("settings.autostart")} />
        <Toggle name="startHidden" label={t("settings.startHidden")} disabled={!autostart} />
        <Toggle name="notifyTrackChange" label={t("settings.notify")} />
        <Toggle name="globalHotkeys" label={t("settings.globalHotkeys")} />
      </fieldset>
      <Group title={t("settings.keyboard")} />
      <Shortcuts />
      <Group title={t("downloads.title")} />
      <DownloadSettings />
      <Group title={t("premium.title")} />
      <Premium />
      <Group title="Spotify" />
      <Spotify onRead={() => void navigate("/library/import")} />
      <Group title="ListenBrainz" />
      <Scrobbling />
      <Group title="Last.fm" />
      <LastFm />
      <Group title={t("lyricsOrder.title")} />
      <LyricsOrder />
      <Group title="Discord" />
      <DiscordSettings />
      <Group title={t("remote.title")} />
      <RemoteSettings />
      <Group title={t("jam.title")} />
      <JamSettings />
      <Group title={t("proxy.title")} />
      <Proxy />
      <Group title={t("settings.data")} />
      <HistorySettings />
      <Backup />
      <Group title={t("settings.about")} />
      <p className="mt-3 text-fg-secondary">Kumo {version}</p>
      <Updates />
      <p className="max-w-xl text-[13px] text-fg-tertiary">{t("settings.credits")}</p>
    </>
  );
}
