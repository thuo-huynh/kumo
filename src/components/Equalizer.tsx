import { useState, type FormEvent } from "react";
import { useTranslation } from "react-i18next";
import { toApiError, type Settings } from "../lib/api";
import { BANDS, gains, PRESETS, RANGE } from "../lib/equalizer";
import { updateSettings, useSettings } from "../stores/settings";
import { toast } from "../stores/ui";
import { secondaryButton } from "./ui";

const field = "h-9 min-w-0 rounded-control border border-hairline-control bg-bg-base px-2 text-[13px]";
const hz = (band: number) => (band < 1000 ? `${band} Hz` : `${band / 1000} kHz`);
const same = (a: number[], b: number[]) => a.every((x, i) => x === b[i]);

export function Equalizer() {
  const { t } = useTranslation();
  const native = useSettings((s) => s.audioEngine === "native");
  const enabled = useSettings((s) => s.eqEnabled);
  const stored = useSettings((s) => s.eqGains);
  const own = useSettings((s) => s.eqPresets);
  const [name, setName] = useState("");
  const now = gains(stored);
  const save = (change: Partial<Settings>) =>
    updateSettings(change).catch((error) => toast(t(`error.${toApiError(error).code}`), "error"));

  const all = [
    ...Object.entries(PRESETS).map(([id, values]) => ({
      id,
      label: t(`equalizer.${id as keyof typeof PRESETS}`),
      values,
    })),
    ...own.map((p) => ({ id: `own:${p.name}`, label: p.name, values: gains(p.gains) })),
  ];
  const chosen = all.find((p) => same(p.values, now))?.id ?? "";
  const mine = own.find((p) => `own:${p.name}` === chosen);

  const keep = (e: FormEvent) => {
    e.preventDefault();
    const wanted = name.trim();
    if (!wanted) return;
    void save({ eqPresets: [...own.filter((p) => p.name !== wanted), { name: wanted, gains: now }] });
    setName("");
  };

  return (
    <fieldset className="mt-6 max-w-xl" disabled={!native}>
      <legend className="mb-2 font-semibold">{t("equalizer.title")}</legend>
      {!native && <p className="mb-2 text-[13px] text-fg-secondary">{t("equalizer.unsupported")}</p>}
      <label className={`flex items-center gap-2 ${native ? "" : "text-fg-disabled"}`}>
        <input
          type="checkbox"
          className="accent-(--k-accent-base)"
          checked={native && enabled}
          onChange={(e) => void save({ eqEnabled: e.target.checked })}
        />
        {t("equalizer.enable")}
      </label>
      <label className="mt-3 flex items-center gap-2">
        {t("equalizer.preset")}
        <select
          className={field}
          value={chosen}
          onChange={(e) => {
            const preset = all.find((p) => p.id === e.target.value);
            if (preset) void save({ eqGains: preset.values });
          }}
        >
          {!chosen && <option value="">{t("equalizer.custom")}</option>}
          {all.map((p) => (
            <option key={p.id} value={p.id}>
              {p.label}
            </option>
          ))}
        </select>
        {mine && (
          <button
            type="button"
            className={secondaryButton}
            onClick={() => void save({ eqPresets: own.filter((p) => p !== mine) })}
          >
            {t("equalizer.delete")}
          </button>
        )}
      </label>
      <div className="mt-3 flex flex-col gap-1">
        {BANDS.map((band, i) => (
          <label key={band} className="flex items-center gap-2 font-mono text-[11px] text-fg-secondary">
            <span className="w-14 text-right">{hz(band)}</span>
            <input
              type="range"
              aria-label={hz(band)}
              className="flex-1 accent-(--k-accent-base)"
              min={-RANGE}
              max={RANGE}
              step={1}
              value={now[i]}
              onChange={(e) => void save({ eqGains: now.map((g, at) => (at === i ? Number(e.target.value) : g)) })}
            />
            <span className="w-12">{`${now[i] > 0 ? "+" : ""}${now[i]} dB`}</span>
          </label>
        ))}
      </div>
      <form onSubmit={keep} className="mt-3 flex gap-2">
        <input
          aria-label={t("equalizer.name")}
          placeholder={t("equalizer.name")}
          maxLength={40}
          className={`flex-1 ${field}`}
          value={name}
          onChange={(e) => setName(e.target.value)}
        />
        <button type="submit" className={secondaryButton}>
          {t("equalizer.save")}
        </button>
      </form>
    </fieldset>
  );
}
