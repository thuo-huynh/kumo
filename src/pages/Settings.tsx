import { useState } from "react";
import { useTranslation } from "react-i18next";
import { ACTIONS, bindings, combo, type Action } from "../lib/shortcuts";
import type { Settings as Model } from "../lib/api";
import { toApiError } from "../lib/api";
import { updateSettings, useSettings } from "../stores/settings";
import { toast } from "../stores/ui";
import { PageTitle, secondaryButton } from "../components/ui";

/** Native radios give arrow-key navigation and grouping for free. */
function Choice<K extends "language" | "theme" | "accentMode">({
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

function Toggle({
  name,
  label,
  disabled,
}: {
  name: "closeToTray" | "autostart" | "startHidden" | "notifyTrackChange" | "globalHotkeys";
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

export default function Settings() {
  const { t } = useTranslation();
  const autostart = useSettings((s) => s.autostart);
  return (
    <>
      <PageTitle>{t("settings.title")}</PageTitle>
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
      <fieldset className="mt-6">
        <legend className="font-semibold">{t("settings.windows")}</legend>
        <Toggle name="closeToTray" label={t("settings.closeToTray")} />
        <Toggle name="autostart" label={t("settings.autostart")} />
        <Toggle name="startHidden" label={t("settings.startHidden")} disabled={!autostart} />
        <Toggle name="notifyTrackChange" label={t("settings.notify")} />
        <Toggle name="globalHotkeys" label={t("settings.globalHotkeys")} />
      </fieldset>
      <Shortcuts />
    </>
  );
}
